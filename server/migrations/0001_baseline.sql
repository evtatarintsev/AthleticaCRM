--
-- PostgreSQL database dump
--

SET LOCAL check_function_bodies = false;

--
-- Name: btree_gist; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS btree_gist WITH SCHEMA public;

--
-- Name: EXTENSION btree_gist; Type: COMMENT; Schema: -; Owner: -
--

COMMENT ON EXTENSION btree_gist IS 'support for indexing common datatypes in GiST';

--
-- Name: pg_trgm; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA public;

--
-- Name: EXTENSION pg_trgm; Type: COMMENT; Schema: -; Owner: -
--

COMMENT ON EXTENSION pg_trgm IS 'text similarity measurement and index searching based on trigrams';

--
-- Name: attendance_kind; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.attendance_kind AS ENUM (
    'regular',
    'one_time'
);

--
-- Name: attendance_label_scope; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.attendance_label_scope AS ENUM (
    'present',
    'absent',
    'any'
);

--
-- Name: attendance_presence; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.attendance_presence AS ENUM (
    'present',
    'absent'
);

--
-- Name: client_state; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.client_state AS ENUM (
    'ACTIVE',
    'ARCHIVED'
);

--
-- Name: custom_field_type; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.custom_field_type AS ENUM (
    'text',
    'number',
    'date',
    'select',
    'boolean',
    'phone',
    'email',
    'url'
);

--
-- Name: day_of_week; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.day_of_week AS ENUM (
    'MONDAY',
    'TUESDAY',
    'WEDNESDAY',
    'THURSDAY',
    'FRIDAY',
    'SATURDAY',
    'SUNDAY'
);

--
-- Name: gender; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.gender AS ENUM (
    'MALE',
    'FEMALE'
);

--
-- Name: org_balance_operation_type; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.org_balance_operation_type AS ENUM (
    'replenishment',
    'bonus',
    'system_fee',
    'admin_credit',
    'admin_debit',
    'login_verification'
);

--
-- Name: payment_status; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.payment_status AS ENUM (
    'pending',
    'paid',
    'cancelled'
);

--
-- Name: session_status; Type: TYPE; Schema: public; Owner: -
--

CREATE TYPE public.session_status AS ENUM (
    'scheduled',
    'completed',
    'cancelled'
);

--
-- Name: assistant_one_pending_card(); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.assistant_one_pending_card() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    self JSONB := to_jsonb(NEW);
BEGIN
    IF NEW.status = 'pending' THEN
        PERFORM 1 FROM assistant_dialogs WHERE id = NEW.dialog_id FOR UPDATE;
        IF EXISTS (SELECT 1 FROM assistant_client_drafts WHERE dialog_id = NEW.dialog_id AND status = 'pending' AND client_id::text IS DISTINCT FROM self->>'client_id')
            OR EXISTS (SELECT 1 FROM assistant_import_drafts WHERE dialog_id = NEW.dialog_id AND status = 'pending' AND id::text IS DISTINCT FROM self->>'id') THEN
            RAISE EXCEPTION 'assistant dialog already has a pending card' USING ERRCODE = 'unique_violation', CONSTRAINT = 'assistant_one_pending_card';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;

--
-- Name: check_ledger_entry(); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.check_ledger_entry() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    entry_id UUID;
    entry ledger_transactions%ROWTYPE;
    posting_count BIGINT;
    total NUMERIC;
    operation_kind VARCHAR(16);
BEGIN
    IF TG_TABLE_NAME = 'ledger_transactions' THEN
        entry_id := NEW.id;
    ELSE
        entry_id := NEW.transaction_id;
    END IF;
    SELECT * INTO STRICT entry FROM ledger_transactions WHERE id = entry_id;
    SELECT count(*), coalesce(sum(amount), 0) INTO posting_count, total
      FROM ledger_postings WHERE transaction_id = entry_id;
    IF posting_count < 2 OR total <> 0 THEN
        RAISE EXCEPTION 'Ledger entry must have at least two postings with zero sum'
            USING ERRCODE = '23514', CONSTRAINT = 'chk_ledger_entry_balanced';
    END IF;
    operation_kind := entry.kind;
    IF entry.kind = 'reversal' THEN
        SELECT kind INTO operation_kind FROM ledger_transactions WHERE id = entry.reverses_id;
        IF operation_kind = 'reversal' THEN
            RAISE EXCEPTION 'Cannot reverse a reversal' USING ERRCODE = '23514', CONSTRAINT = 'chk_ledger_reversal';
        END IF;
    END IF;
    IF EXISTS (
        SELECT 1 FROM ledger_postings p JOIN ledger_accounts a ON a.id = p.account_id
        LEFT JOIN cash_articles c ON c.id = p.article_id
        WHERE p.transaction_id = entry_id AND (
            a.org_id <> entry.org_id OR
            (p.article_id IS NOT NULL AND c.org_id <> entry.org_id) OR
            (a.kind = 'cash' AND operation_kind NOT IN ('transfer', 'opening') AND p.article_id IS NULL)
        )
    ) THEN
        RAISE EXCEPTION 'Ledger posting has invalid organization or cash article'
            USING ERRCODE = '23514', CONSTRAINT = 'chk_ledger_posting_scope_article';
    END IF;
    RETURN NULL;
END;
$$;

--
-- Name: client_contacts_one_primary(); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.client_contacts_one_primary() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM client_contacts c
        WHERE (c.client_id, c.type) IN ((NEW.client_id, NEW.type), (OLD.client_id, OLD.type))
        GROUP BY c.client_id, c.type
        HAVING count(*) FILTER (WHERE c.is_primary) <> 1
    ) THEN
        RAISE EXCEPTION 'client contacts of one type must have exactly one primary'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'ck_client_contacts_one_primary';
    END IF;
    RETURN NULL;
END
$$;

--
-- Name: is_known_timezone(text); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.is_known_timezone(tz text) RETURNS boolean
    LANGUAGE plpgsql STABLE
    AS $$
BEGIN
    PERFORM now() AT TIME ZONE tz;
    RETURN true;
EXCEPTION WHEN invalid_parameter_value THEN
    RETURN false;
END
$$;

--
-- Name: isodow_of(public.day_of_week); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.isodow_of(d public.day_of_week) RETURNS integer
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    AS $$
SELECT CASE d
           WHEN 'MONDAY' THEN 1
           WHEN 'TUESDAY' THEN 2
           WHEN 'WEDNESDAY' THEN 3
           WHEN 'THURSDAY' THEN 4
           WHEN 'FRIDAY' THEN 5
           WHEN 'SATURDAY' THEN 6
           WHEN 'SUNDAY' THEN 7
           END
$$;

--
-- Name: normalized_phone(text); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.normalized_phone(raw text) RETURNS text
    LANGUAGE sql IMMUTABLE STRICT
    AS $$
SELECT CASE
           WHEN length(d) = 11 AND left(d, 1) = '8' THEN '7' || substr(d, 2)
           ELSE d
       END
FROM (SELECT regexp_replace(raw, '[^0-9]', '', 'g') AS d) digits
$$;

--
-- Name: reject_ledger_mutation(); Type: FUNCTION; Schema: public; Owner: -
--

CREATE FUNCTION public.reject_ledger_mutation() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    RAISE EXCEPTION 'Ledger records are immutable'
        USING ERRCODE = '23514', CONSTRAINT = 'chk_ledger_immutable';
END;
$$;

--
-- Name: assistant_client_drafts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_client_drafts (
    client_id uuid NOT NULL,
    dialog_id uuid NOT NULL,
    org_id uuid NOT NULL,
    message_id uuid NOT NULL,
    payload jsonb NOT NULL,
    status text NOT NULL,
    CONSTRAINT assistant_client_drafts_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'executed'::text, 'superseded'::text])))
);

--
-- Name: assistant_dialogs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_dialogs (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    employee_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: assistant_import_drafts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_import_drafts (
    id uuid NOT NULL,
    dialog_id uuid NOT NULL,
    org_id uuid NOT NULL,
    message_id uuid NOT NULL,
    source_id uuid NOT NULL,
    payload jsonb NOT NULL,
    status text NOT NULL,
    receipt jsonb,
    CONSTRAINT assistant_import_drafts_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'executed'::text, 'superseded'::text])))
);

--
-- Name: assistant_import_sources; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_import_sources (
    id uuid NOT NULL,
    dialog_id uuid NOT NULL,
    org_id uuid NOT NULL,
    message_id uuid NOT NULL,
    kind text NOT NULL,
    data jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT assistant_import_sources_kind_check CHECK ((kind = ANY (ARRAY['table'::text, 'photo'::text])))
);

--
-- Name: assistant_messages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_messages (
    id uuid NOT NULL,
    dialog_id uuid NOT NULL,
    org_id uuid NOT NULL,
    "position" bigint NOT NULL,
    role text NOT NULL,
    text text DEFAULT ''::text NOT NULL,
    status text NOT NULL,
    deadline timestamp with time zone NOT NULL,
    blocks jsonb DEFAULT '[]'::jsonb NOT NULL,
    provider_history jsonb DEFAULT '[]'::jsonb NOT NULL,
    error_code text,
    attachments jsonb DEFAULT '[]'::jsonb NOT NULL,
    CONSTRAINT assistant_messages_role_check CHECK ((role = ANY (ARRAY['user'::text, 'assistant'::text]))),
    CONSTRAINT assistant_messages_status_check CHECK ((status = ANY (ARRAY['processing'::text, 'completed'::text, 'failed'::text])))
);

--
-- Name: assistant_messages_position_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.assistant_messages_position_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

--
-- Name: assistant_messages_position_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.assistant_messages_position_seq OWNED BY public.assistant_messages."position";

--
-- Name: assistant_settings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_settings (
    org_id uuid NOT NULL,
    enabled boolean DEFAULT false NOT NULL,
    daily_message_limit integer DEFAULT 100 NOT NULL,
    CONSTRAINT assistant_settings_daily_message_limit_check CHECK ((daily_message_limit > 0))
);

--
-- Name: assistant_usage; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.assistant_usage (
    org_id uuid NOT NULL,
    local_date date NOT NULL,
    accepted_messages integer DEFAULT 0 NOT NULL,
    CONSTRAINT assistant_usage_accepted_messages_check CHECK ((accepted_messages >= 0))
);

--
-- Name: attendance_control_settings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.attendance_control_settings (
    org_id uuid NOT NULL,
    overdue_task_enabled boolean NOT NULL,
    overdue_task_delay_minutes integer NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT attendance_control_settings_overdue_task_delay_minutes_check CHECK (((overdue_task_delay_minutes >= 15) AND (overdue_task_delay_minutes <= 10080)))
);

--
-- Name: attendance_labels; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.attendance_labels (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name text NOT NULL,
    scope public.attendance_label_scope NOT NULL,
    "position" integer DEFAULT 0 NOT NULL,
    archived_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT check_attendance_label_name_not_blank CHECK ((btrim(name) <> ''::text))
);

--
-- Name: audit_logs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.audit_logs (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    user_id uuid,
    username character varying(255) NOT NULL,
    action_type character varying(50) NOT NULL,
    entity_type character varying(100),
    entity_id uuid,
    data jsonb,
    ip_address character varying(45),
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: auth_sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.auth_sessions (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    org_id uuid NOT NULL,
    created_at timestamp with time zone NOT NULL,
    last_seen_at timestamp with time zone NOT NULL,
    user_agent text,
    ip text,
    refresh_jti uuid NOT NULL,
    prev_refresh_jti uuid,
    rotated_at timestamp with time zone NOT NULL
);

--
-- Name: branches; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.branches (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: cash_accounts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.cash_accounts (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    kind character varying(16) NOT NULL,
    branch_id uuid,
    archived boolean DEFAULT false NOT NULL,
    CONSTRAINT cash_accounts_kind_check CHECK (((kind)::text = ANY (ARRAY[('cash'::character varying)::text, ('bank'::character varying)::text, ('acquiring'::character varying)::text, ('online'::character varying)::text]))),
    CONSTRAINT cash_accounts_name_check CHECK ((btrim((name)::text) <> ''::text))
);

--
-- Name: cash_articles; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.cash_articles (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    direction character varying(16) NOT NULL,
    parent_id uuid,
    is_group boolean DEFAULT false NOT NULL,
    system_code character varying(32),
    archived boolean DEFAULT false NOT NULL,
    CONSTRAINT cash_articles_check CHECK ((parent_id IS DISTINCT FROM id)),
    CONSTRAINT cash_articles_check1 CHECK (((system_code IS NULL) OR ((parent_id IS NULL) AND (NOT is_group) AND (NOT archived) AND ((((system_code)::text = 'client_receipts'::text) AND ((direction)::text = 'income'::text)) OR (((system_code)::text = 'client_refunds'::text) AND ((direction)::text = 'expense'::text)))))),
    CONSTRAINT cash_articles_direction_check CHECK (((direction)::text = ANY (ARRAY[('income'::character varying)::text, ('expense'::character varying)::text]))),
    CONSTRAINT cash_articles_name_check CHECK ((btrim((name)::text) <> ''::text))
);

--
-- Name: channel_bindings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.channel_bindings (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    integration_id uuid NOT NULL,
    client_id uuid NOT NULL,
    address text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    last_inbound_at timestamp with time zone
);

--
-- Name: channel_chats; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.channel_chats (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    integration_id uuid NOT NULL,
    address text NOT NULL,
    display_name text DEFAULT ''::text NOT NULL,
    username text,
    phone text,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: channel_integrations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.channel_integrations (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    name text NOT NULL,
    config jsonb DEFAULT '{}'::jsonb NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: client_app_absence_notices; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_app_absence_notices (
    id uuid DEFAULT uuidv7() NOT NULL,
    session_id uuid NOT NULL,
    client_id uuid NOT NULL,
    access_id uuid NOT NULL,
    created_at timestamp with time zone NOT NULL,
    cancelled_at timestamp with time zone
);

--
-- Name: client_app_access; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_app_access (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    client_id uuid NOT NULL,
    phone_digits text NOT NULL,
    status text NOT NULL,
    invited_at timestamp with time zone NOT NULL,
    invite_channel text,
    status_changed_at timestamp with time zone NOT NULL,
    last_seen_at timestamp with time zone,
    not_me_task_id uuid,
    CONSTRAINT ck_client_app_access_status CHECK ((status = ANY (ARRAY['INVITED'::text, 'CONNECTED'::text, 'NOT_ME'::text, 'DISABLED'::text])))
);

--
-- Name: client_app_accounts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_app_accounts (
    id uuid NOT NULL,
    phone_digits text,
    created_at timestamp with time zone NOT NULL,
    terms_accepted_at timestamp with time zone,
    terms_version text,
    deleted_at timestamp with time zone,
    CONSTRAINT ck_client_app_accounts_phone CHECK (((deleted_at IS NULL) = (phone_digits IS NOT NULL))),
    CONSTRAINT ck_client_app_accounts_terms CHECK (((terms_accepted_at IS NULL) = (terms_version IS NULL)))
);

--
-- Name: client_app_codes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_app_codes (
    id uuid NOT NULL,
    phone_digits text NOT NULL,
    code_hash text,
    created_at timestamp with time zone NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    channel text,
    used_at timestamp with time zone,
    outcome text,
    failure_reason text,
    check_id text,
    confirmed_at timestamp with time zone,
    status_checked_at timestamp with time zone,
    charged_org_id uuid,
    CONSTRAINT ck_client_app_codes_channel CHECK ((channel = ANY (ARRAY['TELEGRAM'::text, 'SMS'::text, 'CALL'::text]))),
    CONSTRAINT ck_client_app_codes_check_id CHECK (((channel <> 'CALL'::text) OR (outcome <> 'SENT'::text) OR (check_id IS NOT NULL))),
    CONSTRAINT ck_client_app_codes_code_hash CHECK (((channel = 'CALL'::text) OR (code_hash IS NOT NULL))),
    CONSTRAINT ck_client_app_codes_outcome CHECK ((outcome = ANY (ARRAY['PENDING'::text, 'SENT'::text, 'NO_PAYER'::text, 'UNDELIVERABLE'::text, 'PROVIDER_ERROR'::text])))
);

--
-- Name: client_app_sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_app_sessions (
    id uuid NOT NULL,
    account_id uuid NOT NULL,
    platform text NOT NULL,
    created_at timestamp with time zone NOT NULL,
    last_seen_at timestamp with time zone NOT NULL,
    refresh_jti uuid NOT NULL,
    prev_refresh_jti uuid,
    rotated_at timestamp with time zone NOT NULL,
    user_agent text,
    ip text
);

--
-- Name: client_card_sections; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_card_sections (
    org_id uuid NOT NULL,
    tasks boolean NOT NULL,
    notes boolean NOT NULL,
    chat boolean NOT NULL,
    documents boolean NOT NULL
);

--
-- Name: client_contacts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_contacts (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    client_id uuid NOT NULL,
    type text NOT NULL,
    value text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    label text,
    is_primary boolean DEFAULT false NOT NULL,
    "position" integer DEFAULT 0 NOT NULL
);

--
-- Name: client_docs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_docs (
    id uuid DEFAULT uuidv7() NOT NULL,
    client_id uuid NOT NULL,
    org_id uuid NOT NULL,
    upload_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now()
);

--
-- Name: client_medical_certificates; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_medical_certificates (
    client_id uuid NOT NULL,
    org_id uuid NOT NULL,
    valid_until date,
    doc_id uuid,
    pending_upload_id uuid,
    pending_task_id uuid,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: client_notes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.client_notes (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    client_id uuid NOT NULL,
    author_id uuid NOT NULL,
    text text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone,
    deleted_at timestamp with time zone
);

--
-- Name: clients; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.clients (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    avatar_id uuid,
    birthday date,
    gender public.gender NOT NULL,
    lead_source_id uuid,
    custom_fields jsonb DEFAULT '[]'::jsonb NOT NULL,
    state public.client_state DEFAULT 'ACTIVE'::public.client_state NOT NULL
);

--
-- Name: conversation_read_state; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.conversation_read_state (
    conversation_id uuid NOT NULL,
    org_id uuid NOT NULL,
    last_read_at timestamp with time zone NOT NULL
);

--
-- Name: conversations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.conversations (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    client_id uuid NOT NULL,
    last_message_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: custom_field_definitions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.custom_field_definitions (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    entity_type character varying(50) NOT NULL,
    field_key character varying(100) NOT NULL,
    label character varying(255) NOT NULL,
    field_type public.custom_field_type NOT NULL,
    config jsonb DEFAULT '{}'::jsonb NOT NULL,
    is_required boolean DEFAULT false NOT NULL,
    is_searchable boolean DEFAULT false NOT NULL,
    is_sortable boolean DEFAULT false NOT NULL,
    display_order integer DEFAULT 0 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: disciplines; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.disciplines (
    id uuid DEFAULT uuidv7() CONSTRAINT sports_id_not_null NOT NULL,
    org_id uuid CONSTRAINT sports_org_id_not_null NOT NULL,
    name character varying(255) CONSTRAINT sports_name_not_null NOT NULL,
    created_at timestamp with time zone DEFAULT now() CONSTRAINT sports_created_at_not_null NOT NULL
);

--
-- Name: domain_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.domain_events (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    event_type text NOT NULL,
    payload jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    processed_at timestamp with time zone,
    retry_count integer DEFAULT 0 NOT NULL,
    last_error text,
    next_attempt_at timestamp with time zone DEFAULT now() NOT NULL,
    failed_at timestamp with time zone
);

--
-- Name: employee_branches; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.employee_branches (
    employee_id uuid NOT NULL,
    branch_id uuid NOT NULL
);

--
-- Name: employee_permission_overrides; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.employee_permission_overrides (
    id uuid DEFAULT uuidv7() NOT NULL,
    employee_id uuid NOT NULL,
    permission_key character varying(100) NOT NULL,
    is_granted boolean NOT NULL
);

--
-- Name: employee_roles; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.employee_roles (
    employee_id uuid NOT NULL,
    role_id uuid NOT NULL
);

--
-- Name: employees; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.employees (
    id uuid DEFAULT uuidv7() NOT NULL,
    user_id uuid,
    org_id uuid NOT NULL,
    is_owner boolean DEFAULT false NOT NULL,
    joined_at timestamp with time zone DEFAULT now() NOT NULL,
    name character varying(255) NOT NULL,
    avatar_id uuid,
    phone_no character varying(50),
    email character varying(255),
    all_branches_access boolean DEFAULT true NOT NULL,
    blocked_at timestamp with time zone,
    last_seen_at timestamp with time zone
);

--
-- Name: enrollments; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.enrollments (
    id uuid DEFAULT uuidv7() NOT NULL,
    group_id uuid NOT NULL,
    client_id uuid NOT NULL,
    enrolled_at timestamp with time zone DEFAULT now() NOT NULL,
    left_at timestamp with time zone
);

--
-- Name: group_disciplines; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.group_disciplines (
    group_id uuid NOT NULL,
    discipline_id uuid NOT NULL
);

--
-- Name: group_employees; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.group_employees (
    group_id uuid NOT NULL,
    employee_id uuid NOT NULL
);

--
-- Name: groups; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.groups (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    branch_id uuid NOT NULL,
    shown_in_widgets boolean DEFAULT true NOT NULL
);

--
-- Name: halls; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.halls (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    branch_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: inbound_receipts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.inbound_receipts (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    integration_id uuid NOT NULL,
    from_address text NOT NULL,
    body text NOT NULL,
    state text DEFAULT 'UNRESOLVED'::text NOT NULL,
    resolved_message_id uuid,
    received_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: lead_sources; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.lead_sources (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    description text DEFAULT ''::text NOT NULL
);

--
-- Name: ledger_accounts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ledger_accounts (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    kind character varying(16) NOT NULL,
    cash_account_id uuid,
    client_id uuid,
    sale_id uuid,
    article_id uuid,
    CONSTRAINT chk_ledger_account_owner CHECK (((((kind)::text = 'cash'::text) AND (cash_account_id IS NOT NULL) AND (client_id IS NULL) AND (sale_id IS NULL) AND (article_id IS NULL)) OR (((kind)::text = 'advance'::text) AND (cash_account_id IS NULL) AND (client_id IS NOT NULL) AND (sale_id IS NULL) AND (article_id IS NULL)) OR (((kind)::text = 'receivable'::text) AND (cash_account_id IS NULL) AND (client_id IS NOT NULL) AND (sale_id IS NOT NULL) AND (article_id IS NULL)) OR (((kind)::text = ANY (ARRAY[('income'::character varying)::text, ('expense'::character varying)::text])) AND (cash_account_id IS NULL) AND (client_id IS NULL) AND (sale_id IS NULL) AND (article_id IS NOT NULL)) OR (((kind)::text = ANY (ARRAY[('revenue'::character varying)::text, ('adjustment'::character varying)::text, ('opening'::character varying)::text])) AND (cash_account_id IS NULL) AND (client_id IS NULL) AND (sale_id IS NULL) AND (article_id IS NULL))))
);

--
-- Name: ledger_postings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ledger_postings (
    id uuid DEFAULT uuidv7() NOT NULL,
    transaction_id uuid NOT NULL,
    account_id uuid NOT NULL,
    amount numeric(18,2) NOT NULL,
    article_id uuid,
    CONSTRAINT ledger_postings_amount_check CHECK ((amount <> (0)::numeric))
);

--
-- Name: ledger_transactions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ledger_transactions (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    kind character varying(16) NOT NULL,
    occurred_on date NOT NULL,
    advance_used numeric(18,2) DEFAULT 0 NOT NULL,
    sale_id uuid,
    reverses_id uuid,
    counterparty_employee_id uuid,
    counterparty_text text,
    comment text,
    created_by uuid,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT ledger_transactions_advance_used_check CHECK ((advance_used >= (0)::numeric)),
    CONSTRAINT ledger_transactions_check CHECK ((((kind)::text = 'reversal'::text) = (reverses_id IS NOT NULL))),
    CONSTRAINT ledger_transactions_check1 CHECK ((reverses_id IS DISTINCT FROM id)),
    CONSTRAINT ledger_transactions_check2 CHECK (((counterparty_employee_id IS NULL) OR (counterparty_text IS NULL))),
    CONSTRAINT ledger_transactions_kind_check CHECK (((kind)::text = ANY (ARRAY[('sale'::character varying)::text, ('sale_return'::character varying)::text, ('payment'::character varying)::text, ('payout'::character varying)::text, ('adjustment'::character varying)::text, ('income'::character varying)::text, ('expense'::character varying)::text, ('transfer'::character varying)::text, ('opening'::character varying)::text, ('reversal'::character varying)::text])))
);

--
-- Name: login_failures; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.login_failures (
    login text NOT NULL,
    failed_count integer NOT NULL,
    last_failed_at timestamp with time zone NOT NULL
);

--
-- Name: medical_certificate_settings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.medical_certificate_settings (
    org_id uuid NOT NULL,
    enabled boolean NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: membership_debits; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.membership_debits (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    membership_id uuid NOT NULL,
    client_id uuid NOT NULL,
    session_id uuid NOT NULL,
    kind character varying(16) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    reversed_at timestamp with time zone,
    CONSTRAINT chk_membership_debits_kind CHECK (((kind)::text = ANY (ARRAY[('REGULAR'::character varying)::text, ('DEBT'::character varying)::text])))
);

--
-- Name: membership_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.membership_events (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    membership_id uuid NOT NULL,
    occurred_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    actor_id uuid,
    kind character varying(32) NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL
);

--
-- Name: membership_groups; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.membership_groups (
    membership_id uuid NOT NULL,
    group_id uuid NOT NULL
);

--
-- Name: memberships; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.memberships (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    client_id uuid NOT NULL,
    tariff_plan_id uuid,
    name character varying(255) NOT NULL,
    sessions_total integer,
    sessions_remaining integer,
    start_date date,
    end_date date,
    issued_by uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    state character varying(16) NOT NULL,
    activation_mode character varying(16) NOT NULL,
    activate_on date,
    activation_deadline date,
    duration_value integer NOT NULL,
    duration_unit character varying(16) NOT NULL,
    close_mode character varying(16) NOT NULL,
    issued_on date NOT NULL,
    close_notified_at timestamp with time zone,
    closed_on date,
    close_reason character varying(16),
    freeze_start date,
    freeze_end date,
    freeze_reason text,
    freeze_by uuid,
    sale_item_id uuid NOT NULL,
    CONSTRAINT chk_memberships_activation_mode CHECK (((activation_mode)::text = ANY (ARRAY[('IMMEDIATE'::character varying)::text, ('ON_DATE'::character varying)::text, ('ON_FIRST_VISIT'::character varying)::text]))),
    CONSTRAINT chk_memberships_active_dates CHECK ((((state)::text <> ALL (ARRAY[('ACTIVE'::character varying)::text, ('CLOSED'::character varying)::text])) OR ((start_date IS NOT NULL) AND (end_date IS NOT NULL)))),
    CONSTRAINT chk_memberships_close_mode CHECK (((close_mode)::text = ANY (ARRAY[('MANUAL'::character varying)::text, ('ON_LAST_SESSION'::character varying)::text, ('ON_EXPIRY'::character varying)::text]))),
    CONSTRAINT chk_memberships_close_reason CHECK (((close_reason IS NULL) OR ((close_reason)::text = ANY (ARRAY[('MANUAL'::character varying)::text, ('LAST_SESSION'::character varying)::text, ('EXPIRY'::character varying)::text])))),
    CONSTRAINT chk_memberships_closed CHECK ((((state)::text = 'CLOSED'::text) = ((closed_on IS NOT NULL) AND (close_reason IS NOT NULL)))),
    CONSTRAINT chk_memberships_freeze CHECK ((((freeze_start IS NULL) AND (freeze_end IS NULL) AND (freeze_reason IS NULL) AND (freeze_by IS NULL)) OR ((freeze_start IS NOT NULL) AND (freeze_end IS NOT NULL) AND (freeze_reason IS NOT NULL) AND (freeze_end >= freeze_start) AND ((state)::text = 'ACTIVE'::text)))),
    CONSTRAINT chk_memberships_inactive_dates CHECK ((((state)::text <> 'INACTIVE'::text) OR ((start_date IS NULL) AND (end_date IS NULL)))),
    CONSTRAINT chk_memberships_last_session CHECK ((((close_mode)::text <> 'ON_LAST_SESSION'::text) OR (sessions_total IS NOT NULL))),
    CONSTRAINT chk_memberships_on_date CHECK ((((activation_mode)::text <> 'ON_DATE'::text) OR (activate_on IS NOT NULL))),
    CONSTRAINT chk_memberships_state CHECK (((state)::text = ANY (ARRAY[('INACTIVE'::character varying)::text, ('ACTIVE'::character varying)::text, ('CLOSED'::character varying)::text, ('REVOKED'::character varying)::text])))
);

--
-- Name: message_deliveries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.message_deliveries (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    message_id uuid NOT NULL,
    channel_integration_id uuid NOT NULL,
    recipient_address text NOT NULL,
    state text DEFAULT 'PENDING'::text NOT NULL,
    provider_message_ref text,
    error_code text,
    error_message text,
    attempts integer DEFAULT 0 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    sent_at timestamp with time zone,
    delivered_at timestamp with time zone
);

--
-- Name: messages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.messages (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    conversation_id uuid NOT NULL,
    direction text NOT NULL,
    body text NOT NULL,
    author_kind text,
    author_employee_id uuid,
    received_via uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: notification_recipients; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notification_recipients (
    notification_id uuid NOT NULL,
    employee_id uuid NOT NULL,
    is_read boolean DEFAULT false NOT NULL,
    read_at timestamp with time zone
);

--
-- Name: notifications; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notifications (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    content jsonb NOT NULL
);

--
-- Name: org_balance_journal; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.org_balance_journal (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    amount numeric(12,2) NOT NULL,
    balance_after numeric(12,2) NOT NULL,
    operation_type public.org_balance_operation_type NOT NULL,
    description text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT chk_org_balance_amount_nonzero CHECK ((amount <> (0)::numeric))
);

--
-- Name: org_emails; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.org_emails (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    to_addresses text[] NOT NULL,
    subject text NOT NULL,
    text_body text NOT NULL,
    html_body text NOT NULL,
    status character varying(10) DEFAULT 'PENDING'::character varying NOT NULL,
    attempt_count integer DEFAULT 0 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    sent_at timestamp with time zone,
    last_error text,
    next_attempt_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT ck_org_emails_state CHECK (((((status)::text = 'PENDING'::text) AND (sent_at IS NULL) AND (last_error IS NULL)) OR (((status)::text = 'SENT'::text) AND (sent_at IS NOT NULL) AND (last_error IS NULL)) OR (((status)::text = 'FAILED'::text) AND (sent_at IS NULL) AND (last_error IS NOT NULL))))
);

--
-- Name: organizations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.organizations (
    id uuid DEFAULT uuidv7() NOT NULL,
    name character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    timezone character varying(64) DEFAULT 'UTC'::character varying NOT NULL,
    currency character(3) DEFAULT 'RUB'::bpchar NOT NULL,
    client_app_enabled boolean DEFAULT false NOT NULL,
    CONSTRAINT chk_org_currency CHECK ((currency = ANY (ARRAY['RUB'::bpchar, 'USD'::bpchar, 'EUR'::bpchar, 'KZT'::bpchar, 'BYN'::bpchar, 'UAH'::bpchar]))),
    CONSTRAINT ck_organizations_timezone CHECK (public.is_known_timezone((timezone)::text))
);

--
-- Name: password_resets; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.password_resets (
    user_id uuid NOT NULL,
    token_hash character varying(64) NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    last_sent_at timestamp with time zone NOT NULL,
    used_at timestamp with time zone
);

--
-- Name: payment_transactions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.payment_transactions (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    gateway_name character varying(50) NOT NULL,
    external_payment_id character varying(255) NOT NULL,
    amount numeric(12,2) NOT NULL,
    currency character varying(3) NOT NULL,
    status public.payment_status DEFAULT 'pending'::public.payment_status NOT NULL,
    description character varying(500) NOT NULL,
    created_by uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    confirmed_at timestamp with time zone,
    confirmation_url character varying(2048),
    CONSTRAINT chk_payment_amount_positive CHECK ((amount > (0)::numeric))
);

--
-- Name: TABLE payment_transactions; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON TABLE public.payment_transactions IS 'Платёжные транзакции (история пополнений баланса через внешние шлюзы)';

--
-- Name: COLUMN payment_transactions.gateway_name; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.payment_transactions.gateway_name IS 'Идентификатор шлюза: yookassa, cloudpayments, ...';

--
-- Name: COLUMN payment_transactions.external_payment_id; Type: COMMENT; Schema: public; Owner: -
--

COMMENT ON COLUMN public.payment_transactions.external_payment_id IS 'ID платежа на стороне шлюза (из webhook)';

--
-- Name: role_permissions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.role_permissions (
    role_id uuid NOT NULL,
    permission_key character varying(100) NOT NULL
);

--
-- Name: roles; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.roles (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    template_id character varying(50),
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: sale_items; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.sale_items (
    id uuid DEFAULT uuidv7() NOT NULL,
    sale_id uuid NOT NULL,
    kind character varying(16) NOT NULL,
    name character varying(255) NOT NULL,
    quantity integer NOT NULL,
    unit_price numeric(18,2) NOT NULL,
    amount numeric(18,2) NOT NULL,
    CONSTRAINT sale_items_check CHECK ((amount = ((quantity)::numeric * unit_price))),
    CONSTRAINT sale_items_kind_check CHECK (((kind)::text = ANY (ARRAY[('membership'::character varying)::text, ('service'::character varying)::text]))),
    CONSTRAINT sale_items_name_check CHECK ((btrim((name)::text) <> ''::text)),
    CONSTRAINT sale_items_quantity_check CHECK ((quantity > 0)),
    CONSTRAINT sale_items_unit_price_check CHECK ((unit_price >= (0)::numeric))
);

--
-- Name: sales; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.sales (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    client_id uuid NOT NULL,
    sold_on date NOT NULL,
    created_by uuid,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    cancelled_at timestamp with time zone,
    cancelled_by uuid,
    cancel_reason text,
    CONSTRAINT sales_check CHECK ((((cancelled_at IS NULL) AND (cancelled_by IS NULL) AND (cancel_reason IS NULL)) OR ((cancelled_at IS NOT NULL) AND (cancelled_by IS NOT NULL) AND (btrim(cancel_reason) <> ''::text) AND (cancel_reason IS NOT NULL))))
);

--
-- Name: schedule_slots; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.schedule_slots (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    group_id uuid NOT NULL,
    day_of_week public.day_of_week NOT NULL,
    start_time time without time zone NOT NULL,
    end_time time without time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    hall_id uuid NOT NULL,
    validity daterange NOT NULL,
    CONSTRAINT check_times CHECK ((end_time > start_time)),
    CONSTRAINT check_validity_bounded_below CHECK ((lower(validity) IS NOT NULL)),
    CONSTRAINT check_validity_not_empty CHECK ((NOT isempty(validity)))
);

--
-- Name: schedule_widget_excluded_groups; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.schedule_widget_excluded_groups (
    widget_id uuid NOT NULL,
    group_id uuid NOT NULL
);

--
-- Name: schedule_widgets; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.schedule_widgets (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    branch_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    public_key character varying(64) NOT NULL,
    enabled boolean NOT NULL,
    horizon_days integer NOT NULL,
    show_coaches boolean NOT NULL,
    show_hall boolean NOT NULL,
    show_disciplines boolean NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT chk_schedule_widgets_horizon CHECK (((horizon_days >= 7) AND (horizon_days <= 90)))
);

--
-- Name: session_attendance; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.session_attendance (
    id uuid DEFAULT uuidv7() NOT NULL,
    session_id uuid NOT NULL,
    client_id uuid NOT NULL,
    kind public.attendance_kind NOT NULL,
    presence public.attendance_presence,
    marked_by uuid,
    marked_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: session_attendance_labels; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.session_attendance_labels (
    attendance_id uuid NOT NULL,
    label_id uuid NOT NULL
);

--
-- Name: session_employees; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.session_employees (
    session_id uuid NOT NULL,
    employee_id uuid NOT NULL
);

--
-- Name: session_overdue_tasks; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.session_overdue_tasks (
    session_id uuid NOT NULL,
    org_id uuid NOT NULL,
    task_id uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.sessions (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    group_id uuid,
    date date NOT NULL,
    start_time time without time zone NOT NULL,
    end_time time without time zone NOT NULL,
    status public.session_status DEFAULT 'scheduled'::public.session_status NOT NULL,
    notes text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    origin_date date,
    is_rescheduled boolean DEFAULT false NOT NULL,
    cancelled_at timestamp with time zone,
    completed_at timestamp with time zone,
    hall_id uuid NOT NULL,
    is_employee_assignment_overridden boolean DEFAULT false NOT NULL,
    origin_slot_id uuid,
    CONSTRAINT check_times CHECK ((end_time > start_time)),
    CONSTRAINT sessions_origin_consistent CHECK (((origin_slot_id IS NULL) = (origin_date IS NULL)))
);

--
-- Name: subscription_tariffs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.subscription_tariffs (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    name character varying(255) NOT NULL,
    sessions_count integer,
    duration_value integer NOT NULL,
    duration_unit character varying(16) NOT NULL,
    price numeric(12,2) NOT NULL,
    is_archived boolean DEFAULT false NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: task_attachments; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.task_attachments (
    task_id uuid NOT NULL,
    upload_id uuid NOT NULL
);

--
-- Name: tasks; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.tasks (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    created_by uuid,
    assignee_id uuid,
    client_id uuid,
    title text NOT NULL,
    description text DEFAULT ''::text NOT NULL,
    status text NOT NULL,
    due_date timestamp with time zone,
    due_date_end timestamp with time zone,
    completed_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT ck_tasks_completed_at CHECK (((status = 'COMPLETED'::text) = (completed_at IS NOT NULL))),
    CONSTRAINT tasks_status_check CHECK ((status = ANY (ARRAY['PENDING'::text, 'IN_PROGRESS'::text, 'PAUSED'::text, 'COMPLETED'::text])))
);

--
-- Name: telegram_poll_state; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.telegram_poll_state (
    integration_id uuid NOT NULL,
    bot_id text NOT NULL,
    update_offset bigint DEFAULT 0 NOT NULL,
    lease_owner text,
    lease_until timestamp with time zone
);

--
-- Name: uploads; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.uploads (
    id uuid DEFAULT uuidv7() NOT NULL,
    org_id uuid NOT NULL,
    uploaded_by uuid,
    object_key character varying(512) NOT NULL,
    original_name character varying(255) NOT NULL,
    content_type character varying(128) NOT NULL,
    size_bytes bigint NOT NULL,
    created_at timestamp with time zone DEFAULT now(),
    uploaded_by_client_account uuid,
    CONSTRAINT chk_uploads_single_author CHECK (((uploaded_by IS NULL) <> (uploaded_by_client_account IS NULL)))
);

--
-- Name: user_display_settings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.user_display_settings (
    user_id uuid NOT NULL,
    settings jsonb DEFAULT '{}'::jsonb NOT NULL
);

--
-- Name: user_email_verifications; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.user_email_verifications (
    user_id uuid NOT NULL,
    org_id uuid NOT NULL,
    email text NOT NULL,
    token_hash character varying(64) NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    last_sent_at timestamp with time zone NOT NULL,
    verified_at timestamp with time zone
);

--
-- Name: users; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.users (
    id uuid DEFAULT uuidv7() NOT NULL,
    login character varying(255) NOT NULL,
    password_hash character varying(255) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: assistant_messages position; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_messages ALTER COLUMN "position" SET DEFAULT nextval('public.assistant_messages_position_seq'::regclass);

--
-- Name: organizations organizations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.organizations
    ADD CONSTRAINT organizations_pkey PRIMARY KEY (id);

--
-- Name: users users_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);

--
-- Name: users users_login_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_login_key UNIQUE (login);

--
-- Name: roles roles_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.roles
    ADD CONSTRAINT roles_pkey PRIMARY KEY (id);

--
-- Name: roles roles_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.roles
    ADD CONSTRAINT roles_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_roles_org_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_roles_org_id ON public.roles USING btree (org_id);

--
-- Name: role_permissions role_permissions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.role_permissions
    ADD CONSTRAINT role_permissions_pkey PRIMARY KEY (role_id, permission_key);

--
-- Name: role_permissions role_permissions_role_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.role_permissions
    ADD CONSTRAINT role_permissions_role_id_fkey FOREIGN KEY (role_id) REFERENCES public.roles(id) ON DELETE CASCADE;

--
-- Name: employees employees_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employees
    ADD CONSTRAINT employees_pkey PRIMARY KEY (id);

--
-- Name: employees employees_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employees
    ADD CONSTRAINT employees_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_employees_org_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_employees_org_id ON public.employees USING btree (org_id);

--
-- Name: idx_employees_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_employees_user_id ON public.employees USING btree (user_id);

--
-- Name: employee_permission_overrides employee_permission_overrides_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_permission_overrides
    ADD CONSTRAINT employee_permission_overrides_pkey PRIMARY KEY (id);

--
-- Name: employee_permission_overrides employee_permission_overrides_employee_id_permission_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_permission_overrides
    ADD CONSTRAINT employee_permission_overrides_employee_id_permission_key_key UNIQUE (employee_id, permission_key);

--
-- Name: employee_permission_overrides employee_permission_overrides_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_permission_overrides
    ADD CONSTRAINT employee_permission_overrides_employee_id_fkey FOREIGN KEY (employee_id) REFERENCES public.employees(id) ON DELETE CASCADE;

--
-- Name: employee_roles employee_roles_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_roles
    ADD CONSTRAINT employee_roles_pkey PRIMARY KEY (employee_id, role_id);

--
-- Name: employee_roles employee_roles_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_roles
    ADD CONSTRAINT employee_roles_employee_id_fkey FOREIGN KEY (employee_id) REFERENCES public.employees(id) ON DELETE CASCADE;

--
-- Name: employee_roles employee_roles_role_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_roles
    ADD CONSTRAINT employee_roles_role_id_fkey FOREIGN KEY (role_id) REFERENCES public.roles(id) ON DELETE RESTRICT;

--
-- Name: idx_employee_roles_employee_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_employee_roles_employee_id ON public.employee_roles USING btree (employee_id);

--
-- Name: idx_employee_roles_role_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_employee_roles_role_id ON public.employee_roles USING btree (role_id);

--
-- Name: employees employees_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employees
    ADD CONSTRAINT employees_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: clients clients_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.clients
    ADD CONSTRAINT clients_pkey PRIMARY KEY (id);

--
-- Name: clients clients_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.clients
    ADD CONSTRAINT clients_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: groups groups_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_pkey PRIMARY KEY (id);

--
-- Name: groups groups_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: disciplines sports_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.disciplines
    ADD CONSTRAINT sports_pkey PRIMARY KEY (id);

--
-- Name: disciplines disciplines_org_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.disciplines
    ADD CONSTRAINT disciplines_org_name_unique UNIQUE (org_id, name);

--
-- Name: disciplines sports_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.disciplines
    ADD CONSTRAINT sports_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: uploads uploads_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.uploads
    ADD CONSTRAINT uploads_pkey PRIMARY KEY (id);

--
-- Name: uploads uploads_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.uploads
    ADD CONSTRAINT uploads_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: uploads uploads_uploaded_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.uploads
    ADD CONSTRAINT uploads_uploaded_by_fkey FOREIGN KEY (uploaded_by) REFERENCES public.users(id);

--
-- Name: clients clients_avatar_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.clients
    ADD CONSTRAINT clients_avatar_id_fkey FOREIGN KEY (avatar_id) REFERENCES public.uploads(id) ON DELETE SET NULL;

--
-- Name: schedule_slots schedule_slots_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_slots
    ADD CONSTRAINT schedule_slots_pkey PRIMARY KEY (id);

--
-- Name: schedule_slots schedule_slots_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_slots
    ADD CONSTRAINT schedule_slots_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: schedule_slots schedule_slots_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_slots
    ADD CONSTRAINT schedule_slots_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: idx_schedule_slots_group; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_schedule_slots_group ON public.schedule_slots USING btree (group_id);

--
-- Name: audit_logs audit_logs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.audit_logs
    ADD CONSTRAINT audit_logs_pkey PRIMARY KEY (id);

--
-- Name: audit_logs audit_logs_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.audit_logs
    ADD CONSTRAINT audit_logs_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: audit_logs audit_logs_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.audit_logs
    ADD CONSTRAINT audit_logs_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE SET NULL;

--
-- Name: idx_audit_org_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_org_created ON public.audit_logs USING btree (org_id, created_at DESC);

--
-- Name: idx_audit_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_user_id ON public.audit_logs USING btree (user_id);

--
-- Name: idx_audit_action_type; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_action_type ON public.audit_logs USING btree (action_type);

--
-- Name: idx_audit_entity; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_entity ON public.audit_logs USING btree (entity_type, entity_id);

--
-- Name: sessions sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_pkey PRIMARY KEY (id);

--
-- Name: sessions sessions_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_sessions_org_date; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sessions_org_date ON public.sessions USING btree (org_id, date);

--
-- Name: idx_sessions_group; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sessions_group ON public.sessions USING btree (group_id);

--
-- Name: idx_sessions_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sessions_status ON public.sessions USING btree (org_id, status);

--
-- Name: employees employees_avatar_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employees
    ADD CONSTRAINT employees_avatar_id_fkey FOREIGN KEY (avatar_id) REFERENCES public.uploads(id) ON DELETE SET NULL;

--
-- Name: groups uq_groups_org_name; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT uq_groups_org_name UNIQUE (org_id, name);

--
-- Name: group_disciplines group_disciplines_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_disciplines
    ADD CONSTRAINT group_disciplines_pkey PRIMARY KEY (group_id, discipline_id);

--
-- Name: group_disciplines group_disciplines_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_disciplines
    ADD CONSTRAINT group_disciplines_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: group_disciplines group_disciplines_discipline_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_disciplines
    ADD CONSTRAINT group_disciplines_discipline_id_fkey FOREIGN KEY (discipline_id) REFERENCES public.disciplines(id) ON DELETE CASCADE;

--
-- Name: notifications notifications_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notifications
    ADD CONSTRAINT notifications_pkey PRIMARY KEY (id);

--
-- Name: notifications notifications_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notifications
    ADD CONSTRAINT notifications_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_notifications_org_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notifications_org_id ON public.notifications USING btree (org_id);

--
-- Name: client_docs client_docs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_docs
    ADD CONSTRAINT client_docs_pkey PRIMARY KEY (id);

--
-- Name: client_docs client_docs_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_docs
    ADD CONSTRAINT client_docs_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: client_docs client_docs_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_docs
    ADD CONSTRAINT client_docs_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: client_docs client_docs_upload_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_docs
    ADD CONSTRAINT client_docs_upload_id_fkey FOREIGN KEY (upload_id) REFERENCES public.uploads(id);

--
-- Name: idx_client_docs_client_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_docs_client_id ON public.client_docs USING btree (client_id);

--
-- Name: org_emails org_emails_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.org_emails
    ADD CONSTRAINT org_emails_pkey PRIMARY KEY (id);

--
-- Name: org_emails org_emails_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.org_emails
    ADD CONSTRAINT org_emails_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: org_balance_journal org_balance_journal_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.org_balance_journal
    ADD CONSTRAINT org_balance_journal_pkey PRIMARY KEY (id);

--
-- Name: org_balance_journal org_balance_journal_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.org_balance_journal
    ADD CONSTRAINT org_balance_journal_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_org_balance_journal_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_org_balance_journal_org ON public.org_balance_journal USING btree (org_id, created_at DESC);

--
-- Name: idx_org_balance_journal_type; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_org_balance_journal_type ON public.org_balance_journal USING btree (operation_type);

--
-- Name: enrollments enrollments_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.enrollments
    ADD CONSTRAINT enrollments_pkey PRIMARY KEY (id);

--
-- Name: enrollments enrollments_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.enrollments
    ADD CONSTRAINT enrollments_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: enrollments enrollments_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.enrollments
    ADD CONSTRAINT enrollments_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: uq_active_enrollment; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_active_enrollment ON public.enrollments USING btree (client_id, group_id) WHERE (left_at IS NULL);

--
-- Name: idx_enrollments_group; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_enrollments_group ON public.enrollments USING btree (group_id);

--
-- Name: idx_enrollments_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_enrollments_client ON public.enrollments USING btree (client_id);

--
-- Name: domain_events domain_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.domain_events
    ADD CONSTRAINT domain_events_pkey PRIMARY KEY (id);

--
-- Name: branches branches_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.branches
    ADD CONSTRAINT branches_pkey PRIMARY KEY (id);

--
-- Name: branches branches_org_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.branches
    ADD CONSTRAINT branches_org_name_unique UNIQUE (org_id, name);

--
-- Name: branches branches_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.branches
    ADD CONSTRAINT branches_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: employee_branches employee_branches_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_branches
    ADD CONSTRAINT employee_branches_pkey PRIMARY KEY (employee_id, branch_id);

--
-- Name: employee_branches employee_branches_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_branches
    ADD CONSTRAINT employee_branches_employee_id_fkey FOREIGN KEY (employee_id) REFERENCES public.employees(id) ON DELETE CASCADE;

--
-- Name: employee_branches employee_branches_branch_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employee_branches
    ADD CONSTRAINT employee_branches_branch_id_fkey FOREIGN KEY (branch_id) REFERENCES public.branches(id) ON DELETE CASCADE;

--
-- Name: groups groups_branch_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_branch_id_fkey FOREIGN KEY (branch_id) REFERENCES public.branches(id);

--
-- Name: halls halls_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.halls
    ADD CONSTRAINT halls_pkey PRIMARY KEY (id);

--
-- Name: halls halls_org_branch_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.halls
    ADD CONSTRAINT halls_org_branch_name_unique UNIQUE (org_id, branch_id, name);

--
-- Name: halls halls_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.halls
    ADD CONSTRAINT halls_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: halls halls_branch_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.halls
    ADD CONSTRAINT halls_branch_id_fkey FOREIGN KEY (branch_id) REFERENCES public.branches(id);

--
-- Name: idx_halls_org_branch_name; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_halls_org_branch_name ON public.halls USING btree (org_id, branch_id, name);

--
-- Name: lead_sources lead_sources_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lead_sources
    ADD CONSTRAINT lead_sources_pkey PRIMARY KEY (id);

--
-- Name: lead_sources lead_sources_org_name_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lead_sources
    ADD CONSTRAINT lead_sources_org_name_unique UNIQUE (org_id, name);

--
-- Name: lead_sources lead_sources_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.lead_sources
    ADD CONSTRAINT lead_sources_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: clients clients_lead_source_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.clients
    ADD CONSTRAINT clients_lead_source_id_fkey FOREIGN KEY (lead_source_id) REFERENCES public.lead_sources(id);

--
-- Name: schedule_slots schedule_slots_hall_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_slots
    ADD CONSTRAINT schedule_slots_hall_id_fkey FOREIGN KEY (hall_id) REFERENCES public.halls(id);

--
-- Name: sessions sessions_hall_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_hall_id_fkey FOREIGN KEY (hall_id) REFERENCES public.halls(id);

--
-- Name: custom_field_definitions custom_field_definitions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.custom_field_definitions
    ADD CONSTRAINT custom_field_definitions_pkey PRIMARY KEY (id);

--
-- Name: custom_field_definitions custom_field_definitions_org_entity_key_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.custom_field_definitions
    ADD CONSTRAINT custom_field_definitions_org_entity_key_unique UNIQUE (org_id, entity_type, field_key);

--
-- Name: custom_field_definitions custom_field_definitions_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.custom_field_definitions
    ADD CONSTRAINT custom_field_definitions_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_custom_field_definitions_org_entity; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_custom_field_definitions_org_entity ON public.custom_field_definitions USING btree (org_id, entity_type);

--
-- Name: group_employees group_employees_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_employees
    ADD CONSTRAINT group_employees_pkey PRIMARY KEY (group_id, employee_id);

--
-- Name: group_employees group_employees_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_employees
    ADD CONSTRAINT group_employees_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: group_employees group_employees_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_employees
    ADD CONSTRAINT group_employees_employee_id_fkey FOREIGN KEY (employee_id) REFERENCES public.employees(id) ON DELETE CASCADE;

--
-- Name: idx_group_employees_employee; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_group_employees_employee ON public.group_employees USING btree (employee_id);

--
-- Name: session_employees session_employees_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_employees
    ADD CONSTRAINT session_employees_pkey PRIMARY KEY (session_id, employee_id);

--
-- Name: session_employees session_employees_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_employees
    ADD CONSTRAINT session_employees_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.sessions(id) ON DELETE CASCADE;

--
-- Name: session_employees session_employees_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_employees
    ADD CONSTRAINT session_employees_employee_id_fkey FOREIGN KEY (employee_id) REFERENCES public.employees(id) ON DELETE CASCADE;

--
-- Name: idx_session_employees_employee; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_session_employees_employee ON public.session_employees USING btree (employee_id);

--
-- Name: user_display_settings user_display_settings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_display_settings
    ADD CONSTRAINT user_display_settings_pkey PRIMARY KEY (user_id);

--
-- Name: user_display_settings user_display_settings_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_display_settings
    ADD CONSTRAINT user_display_settings_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: tasks tasks_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_pkey PRIMARY KEY (id);

--
-- Name: tasks tasks_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: tasks tasks_created_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_created_by_fkey FOREIGN KEY (created_by) REFERENCES public.employees(id);

--
-- Name: tasks tasks_assignee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_assignee_id_fkey FOREIGN KEY (assignee_id) REFERENCES public.employees(id);

--
-- Name: tasks tasks_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tasks
    ADD CONSTRAINT tasks_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id);

--
-- Name: tasks_org_assignee_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tasks_org_assignee_idx ON public.tasks USING btree (org_id, assignee_id) WHERE (assignee_id IS NOT NULL);

--
-- Name: tasks_org_status_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tasks_org_status_idx ON public.tasks USING btree (org_id, status);

--
-- Name: tasks_org_due_date_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tasks_org_due_date_idx ON public.tasks USING btree (org_id, due_date) WHERE (due_date IS NOT NULL);

--
-- Name: tasks_client_idx; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX tasks_client_idx ON public.tasks USING btree (client_id) WHERE (client_id IS NOT NULL);

--
-- Name: task_attachments task_attachments_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.task_attachments
    ADD CONSTRAINT task_attachments_pkey PRIMARY KEY (task_id, upload_id);

--
-- Name: task_attachments task_attachments_task_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.task_attachments
    ADD CONSTRAINT task_attachments_task_id_fkey FOREIGN KEY (task_id) REFERENCES public.tasks(id) ON DELETE CASCADE;

--
-- Name: task_attachments task_attachments_upload_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.task_attachments
    ADD CONSTRAINT task_attachments_upload_id_fkey FOREIGN KEY (upload_id) REFERENCES public.uploads(id);

--
-- Name: payment_transactions payment_transactions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.payment_transactions
    ADD CONSTRAINT payment_transactions_pkey PRIMARY KEY (id);

--
-- Name: payment_transactions uq_gateway_external_id; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.payment_transactions
    ADD CONSTRAINT uq_gateway_external_id UNIQUE (gateway_name, external_payment_id);

--
-- Name: payment_transactions payment_transactions_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.payment_transactions
    ADD CONSTRAINT payment_transactions_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: payment_transactions payment_transactions_created_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.payment_transactions
    ADD CONSTRAINT payment_transactions_created_by_fkey FOREIGN KEY (created_by) REFERENCES public.employees(id);

--
-- Name: idx_payment_transactions_lookup; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_payment_transactions_lookup ON public.payment_transactions USING btree (gateway_name, external_payment_id);

--
-- Name: idx_payment_transactions_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_payment_transactions_org ON public.payment_transactions USING btree (org_id, created_at DESC);

--
-- Name: client_notes client_notes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_notes
    ADD CONSTRAINT client_notes_pkey PRIMARY KEY (id);

--
-- Name: client_notes client_notes_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_notes
    ADD CONSTRAINT client_notes_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: client_notes client_notes_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_notes
    ADD CONSTRAINT client_notes_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: client_notes client_notes_author_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_notes
    ADD CONSTRAINT client_notes_author_id_fkey FOREIGN KEY (author_id) REFERENCES public.employees(id) ON DELETE RESTRICT;

--
-- Name: idx_client_notes_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_notes_client ON public.client_notes USING btree (client_id, created_at DESC) WHERE (deleted_at IS NULL);

--
-- Name: channel_integrations channel_integrations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_integrations
    ADD CONSTRAINT channel_integrations_pkey PRIMARY KEY (id);

--
-- Name: idx_channel_integrations_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_channel_integrations_org ON public.channel_integrations USING btree (org_id);

--
-- Name: conversations conversations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.conversations
    ADD CONSTRAINT conversations_pkey PRIMARY KEY (id);

--
-- Name: conversations conversations_org_id_client_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.conversations
    ADD CONSTRAINT conversations_org_id_client_id_key UNIQUE (org_id, client_id);

--
-- Name: messages messages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.messages
    ADD CONSTRAINT messages_pkey PRIMARY KEY (id);

--
-- Name: messages messages_conversation_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.messages
    ADD CONSTRAINT messages_conversation_id_fkey FOREIGN KEY (conversation_id) REFERENCES public.conversations(id) ON DELETE CASCADE;

--
-- Name: idx_messages_conversation; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_messages_conversation ON public.messages USING btree (conversation_id, created_at);

--
-- Name: message_deliveries message_deliveries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_deliveries
    ADD CONSTRAINT message_deliveries_pkey PRIMARY KEY (id);

--
-- Name: message_deliveries message_deliveries_message_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_deliveries
    ADD CONSTRAINT message_deliveries_message_id_fkey FOREIGN KEY (message_id) REFERENCES public.messages(id) ON DELETE CASCADE;

--
-- Name: message_deliveries message_deliveries_channel_integration_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_deliveries
    ADD CONSTRAINT message_deliveries_channel_integration_id_fkey FOREIGN KEY (channel_integration_id) REFERENCES public.channel_integrations(id);

--
-- Name: idx_deliveries_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_deliveries_pending ON public.message_deliveries USING btree (created_at) WHERE (state = 'PENDING'::text);

--
-- Name: idx_deliveries_message; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_deliveries_message ON public.message_deliveries USING btree (message_id);

--
-- Name: idx_deliveries_provider_ref; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_deliveries_provider_ref ON public.message_deliveries USING btree (provider_message_ref) WHERE (provider_message_ref IS NOT NULL);

--
-- Name: conversation_read_state conversation_read_state_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.conversation_read_state
    ADD CONSTRAINT conversation_read_state_pkey PRIMARY KEY (conversation_id);

--
-- Name: conversation_read_state conversation_read_state_conversation_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.conversation_read_state
    ADD CONSTRAINT conversation_read_state_conversation_id_fkey FOREIGN KEY (conversation_id) REFERENCES public.conversations(id) ON DELETE CASCADE;

--
-- Name: subscription_tariffs subscription_tariffs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.subscription_tariffs
    ADD CONSTRAINT subscription_tariffs_pkey PRIMARY KEY (id);

--
-- Name: subscription_tariffs subscription_tariffs_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.subscription_tariffs
    ADD CONSTRAINT subscription_tariffs_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: memberships memberships_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_pkey PRIMARY KEY (id);

--
-- Name: memberships memberships_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: memberships memberships_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: memberships memberships_tariff_plan_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_tariff_plan_id_fkey FOREIGN KEY (tariff_plan_id) REFERENCES public.subscription_tariffs(id);

--
-- Name: memberships memberships_issued_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_issued_by_fkey FOREIGN KEY (issued_by) REFERENCES public.employees(id) ON DELETE SET NULL;

--
-- Name: idx_memberships_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_memberships_client ON public.memberships USING btree (client_id, created_at DESC);

--
-- Name: idx_memberships_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_memberships_org ON public.memberships USING btree (org_id);

--
-- Name: client_contacts client_contacts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_contacts
    ADD CONSTRAINT client_contacts_pkey PRIMARY KEY (id);

--
-- Name: idx_client_contacts_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_contacts_client ON public.client_contacts USING btree (client_id);

--
-- Name: idx_client_contacts_lookup; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_contacts_lookup ON public.client_contacts USING btree (org_id, type, value);

--
-- Name: idx_clients_active; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_clients_active ON public.clients USING btree (org_id) WHERE (state = 'ACTIVE'::public.client_state);

--
-- Name: idx_clients_name_trgm; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_clients_name_trgm ON public.clients USING gin (name public.gin_trgm_ops);

--
-- Name: notification_recipients notification_recipients_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_recipients
    ADD CONSTRAINT notification_recipients_pkey PRIMARY KEY (notification_id, employee_id);

--
-- Name: notification_recipients notification_recipients_notification_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_recipients
    ADD CONSTRAINT notification_recipients_notification_id_fkey FOREIGN KEY (notification_id) REFERENCES public.notifications(id) ON DELETE CASCADE;

--
-- Name: notification_recipients notification_recipients_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_recipients
    ADD CONSTRAINT notification_recipients_employee_id_fkey FOREIGN KEY (employee_id) REFERENCES public.employees(id) ON DELETE CASCADE;

--
-- Name: idx_notification_recipients_employee_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_recipients_employee_id ON public.notification_recipients USING btree (employee_id);

--
-- Name: schedule_slots no_overlapping_slot_versions; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_slots
    ADD CONSTRAINT no_overlapping_slot_versions EXCLUDE USING gist (group_id WITH =, day_of_week WITH =, start_time WITH =, validity WITH &&);

--
-- Name: idx_schedule_slots_group_validity; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_schedule_slots_group_validity ON public.schedule_slots USING gist (group_id, validity);

--
-- Name: sessions sessions_origin_slot_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_origin_slot_id_fkey FOREIGN KEY (origin_slot_id) REFERENCES public.schedule_slots(id) ON DELETE RESTRICT;

--
-- Name: idx_sessions_origin_slot; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sessions_origin_slot ON public.sessions USING btree (origin_slot_id);

--
-- Name: uq_sessions_origin; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_sessions_origin ON public.sessions USING btree (origin_slot_id, origin_date);

--
-- Name: sessions sessions_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE RESTRICT;

--
-- Name: attendance_labels attendance_labels_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.attendance_labels
    ADD CONSTRAINT attendance_labels_pkey PRIMARY KEY (id);

--
-- Name: attendance_labels attendance_labels_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.attendance_labels
    ADD CONSTRAINT attendance_labels_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: uq_attendance_labels_org_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_attendance_labels_org_name ON public.attendance_labels USING btree (org_id, lower(name));

--
-- Name: session_attendance session_attendance_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance
    ADD CONSTRAINT session_attendance_pkey PRIMARY KEY (id);

--
-- Name: session_attendance session_attendance_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance
    ADD CONSTRAINT session_attendance_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.sessions(id) ON DELETE CASCADE;

--
-- Name: session_attendance session_attendance_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance
    ADD CONSTRAINT session_attendance_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: session_attendance session_attendance_marked_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance
    ADD CONSTRAINT session_attendance_marked_by_fkey FOREIGN KEY (marked_by) REFERENCES public.employees(id) ON DELETE SET NULL;

--
-- Name: uq_session_attendance_session_client; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_session_attendance_session_client ON public.session_attendance USING btree (session_id, client_id);

--
-- Name: idx_session_attendance_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_session_attendance_client ON public.session_attendance USING btree (client_id);

--
-- Name: session_attendance_labels session_attendance_labels_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance_labels
    ADD CONSTRAINT session_attendance_labels_pkey PRIMARY KEY (attendance_id, label_id);

--
-- Name: session_attendance_labels session_attendance_labels_attendance_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance_labels
    ADD CONSTRAINT session_attendance_labels_attendance_id_fkey FOREIGN KEY (attendance_id) REFERENCES public.session_attendance(id) ON DELETE CASCADE;

--
-- Name: session_attendance_labels session_attendance_labels_label_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_attendance_labels
    ADD CONSTRAINT session_attendance_labels_label_id_fkey FOREIGN KEY (label_id) REFERENCES public.attendance_labels(id) ON DELETE RESTRICT;

--
-- Name: idx_session_attendance_labels_label; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_session_attendance_labels_label ON public.session_attendance_labels USING btree (label_id);

--
-- Name: channel_bindings channel_bindings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_bindings
    ADD CONSTRAINT channel_bindings_pkey PRIMARY KEY (id);

--
-- Name: channel_bindings channel_bindings_integration_id_address_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_bindings
    ADD CONSTRAINT channel_bindings_integration_id_address_key UNIQUE (integration_id, address);

--
-- Name: channel_bindings channel_bindings_integration_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_bindings
    ADD CONSTRAINT channel_bindings_integration_id_fkey FOREIGN KEY (integration_id) REFERENCES public.channel_integrations(id) ON DELETE CASCADE;

--
-- Name: channel_bindings channel_bindings_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_bindings
    ADD CONSTRAINT channel_bindings_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: idx_channel_bindings_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_channel_bindings_client ON public.channel_bindings USING btree (integration_id, client_id);

--
-- Name: inbound_receipts inbound_receipts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.inbound_receipts
    ADD CONSTRAINT inbound_receipts_pkey PRIMARY KEY (id);

--
-- Name: inbound_receipts inbound_receipts_integration_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.inbound_receipts
    ADD CONSTRAINT inbound_receipts_integration_id_fkey FOREIGN KEY (integration_id) REFERENCES public.channel_integrations(id) ON DELETE CASCADE;

--
-- Name: idx_inbound_receipts_unresolved; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_inbound_receipts_unresolved ON public.inbound_receipts USING btree (org_id, received_at) WHERE (state = 'UNRESOLVED'::text);

--
-- Name: idx_message_deliveries_channel; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_message_deliveries_channel ON public.message_deliveries USING btree (channel_integration_id);

--
-- Name: idx_inbound_receipts_integration; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_inbound_receipts_integration ON public.inbound_receipts USING btree (integration_id);

--
-- Name: idx_memberships_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_memberships_pending ON public.memberships USING btree (state) WHERE ((state)::text = ANY (ARRAY[('INACTIVE'::character varying)::text, ('ACTIVE'::character varying)::text]));

--
-- Name: membership_events membership_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_events
    ADD CONSTRAINT membership_events_pkey PRIMARY KEY (id);

--
-- Name: membership_events membership_events_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_events
    ADD CONSTRAINT membership_events_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: membership_events membership_events_membership_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_events
    ADD CONSTRAINT membership_events_membership_id_fkey FOREIGN KEY (membership_id) REFERENCES public.memberships(id) ON DELETE CASCADE;

--
-- Name: idx_membership_events_membership; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_membership_events_membership ON public.membership_events USING btree (membership_id, occurred_at DESC);

--
-- Name: membership_groups membership_groups_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_groups
    ADD CONSTRAINT membership_groups_pkey PRIMARY KEY (membership_id, group_id);

--
-- Name: membership_groups membership_groups_membership_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_groups
    ADD CONSTRAINT membership_groups_membership_id_fkey FOREIGN KEY (membership_id) REFERENCES public.memberships(id) ON DELETE CASCADE;

--
-- Name: membership_groups membership_groups_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_groups
    ADD CONSTRAINT membership_groups_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: idx_membership_groups_group; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_membership_groups_group ON public.membership_groups USING btree (group_id);

--
-- Name: idx_domain_events_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_domain_events_pending ON public.domain_events USING btree (next_attempt_at) WHERE ((processed_at IS NULL) AND (failed_at IS NULL));

--
-- Name: membership_debits membership_debits_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_debits
    ADD CONSTRAINT membership_debits_pkey PRIMARY KEY (id);

--
-- Name: membership_debits membership_debits_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_debits
    ADD CONSTRAINT membership_debits_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: membership_debits membership_debits_membership_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_debits
    ADD CONSTRAINT membership_debits_membership_id_fkey FOREIGN KEY (membership_id) REFERENCES public.memberships(id) ON DELETE CASCADE;

--
-- Name: membership_debits membership_debits_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_debits
    ADD CONSTRAINT membership_debits_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: membership_debits membership_debits_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.membership_debits
    ADD CONSTRAINT membership_debits_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.sessions(id) ON DELETE CASCADE;

--
-- Name: uq_membership_debits_active; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_membership_debits_active ON public.membership_debits USING btree (session_id, client_id) WHERE (reversed_at IS NULL);

--
-- Name: idx_membership_debits_membership; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_membership_debits_membership ON public.membership_debits USING btree (membership_id);

--
-- Name: telegram_poll_state telegram_poll_state_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.telegram_poll_state
    ADD CONSTRAINT telegram_poll_state_pkey PRIMARY KEY (integration_id);

--
-- Name: telegram_poll_state telegram_poll_state_integration_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.telegram_poll_state
    ADD CONSTRAINT telegram_poll_state_integration_id_fkey FOREIGN KEY (integration_id) REFERENCES public.channel_integrations(id) ON DELETE CASCADE;

--
-- Name: channel_chats channel_chats_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_chats
    ADD CONSTRAINT channel_chats_pkey PRIMARY KEY (id);

--
-- Name: channel_chats channel_chats_integration_id_address_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_chats
    ADD CONSTRAINT channel_chats_integration_id_address_key UNIQUE (integration_id, address);

--
-- Name: channel_chats channel_chats_integration_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.channel_chats
    ADD CONSTRAINT channel_chats_integration_id_fkey FOREIGN KEY (integration_id) REFERENCES public.channel_integrations(id) ON DELETE CASCADE;

--
-- Name: uq_channel_integrations_telegram_token; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_channel_integrations_telegram_token ON public.channel_integrations USING btree (((config ->> 'botToken'::text))) WHERE ((config ->> 'type'::text) = 'telegram_bot'::text);

--
-- Name: idx_inbound_receipts_unresolved_chat; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_inbound_receipts_unresolved_chat ON public.inbound_receipts USING btree (integration_id, from_address, received_at) WHERE (state = 'UNRESOLVED'::text);

--
-- Name: idx_conversations_org_last_message; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_conversations_org_last_message ON public.conversations USING btree (org_id, last_message_at DESC) WHERE (last_message_at IS NOT NULL);

--
-- Name: attendance_control_settings attendance_control_settings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.attendance_control_settings
    ADD CONSTRAINT attendance_control_settings_pkey PRIMARY KEY (org_id);

--
-- Name: attendance_control_settings attendance_control_settings_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.attendance_control_settings
    ADD CONSTRAINT attendance_control_settings_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: session_overdue_tasks session_overdue_tasks_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_overdue_tasks
    ADD CONSTRAINT session_overdue_tasks_pkey PRIMARY KEY (session_id);

--
-- Name: session_overdue_tasks session_overdue_tasks_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_overdue_tasks
    ADD CONSTRAINT session_overdue_tasks_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.sessions(id) ON DELETE CASCADE;

--
-- Name: session_overdue_tasks session_overdue_tasks_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_overdue_tasks
    ADD CONSTRAINT session_overdue_tasks_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: session_overdue_tasks session_overdue_tasks_task_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_overdue_tasks
    ADD CONSTRAINT session_overdue_tasks_task_id_fkey FOREIGN KEY (task_id) REFERENCES public.tasks(id) ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED;

--
-- Name: idx_sessions_scheduled_date; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sessions_scheduled_date ON public.sessions USING btree (date) WHERE (status = 'scheduled'::public.session_status);

--
-- Name: memberships memberships_freeze_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_freeze_by_fkey FOREIGN KEY (freeze_by) REFERENCES public.employees(id) ON DELETE SET NULL;

--
-- Name: employees employees_id_org_unique; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employees
    ADD CONSTRAINT employees_id_org_unique UNIQUE (id, org_id);

--
-- Name: assistant_settings assistant_settings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_settings
    ADD CONSTRAINT assistant_settings_pkey PRIMARY KEY (org_id);

--
-- Name: assistant_settings assistant_settings_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_settings
    ADD CONSTRAINT assistant_settings_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: assistant_usage assistant_usage_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_usage
    ADD CONSTRAINT assistant_usage_pkey PRIMARY KEY (org_id, local_date);

--
-- Name: assistant_usage assistant_usage_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_usage
    ADD CONSTRAINT assistant_usage_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: assistant_dialogs assistant_dialogs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_dialogs
    ADD CONSTRAINT assistant_dialogs_pkey PRIMARY KEY (id);

--
-- Name: assistant_dialogs assistant_dialogs_id_org_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_dialogs
    ADD CONSTRAINT assistant_dialogs_id_org_id_key UNIQUE (id, org_id);

--
-- Name: assistant_dialogs assistant_dialogs_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_dialogs
    ADD CONSTRAINT assistant_dialogs_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: assistant_dialogs assistant_dialogs_employee_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_dialogs
    ADD CONSTRAINT assistant_dialogs_employee_id_org_id_fkey FOREIGN KEY (employee_id, org_id) REFERENCES public.employees(id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_dialogs_current; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX assistant_dialogs_current ON public.assistant_dialogs USING btree (org_id, employee_id, created_at DESC, id DESC);

--
-- Name: assistant_messages assistant_messages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_messages
    ADD CONSTRAINT assistant_messages_pkey PRIMARY KEY (id);

--
-- Name: assistant_messages assistant_messages_id_dialog_id_org_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_messages
    ADD CONSTRAINT assistant_messages_id_dialog_id_org_id_key UNIQUE (id, dialog_id, org_id);

--
-- Name: assistant_messages assistant_messages_dialog_id_position_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_messages
    ADD CONSTRAINT assistant_messages_dialog_id_position_key UNIQUE (dialog_id, "position");

--
-- Name: assistant_messages assistant_messages_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_messages
    ADD CONSTRAINT assistant_messages_dialog_id_org_id_fkey FOREIGN KEY (dialog_id, org_id) REFERENCES public.assistant_dialogs(id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_one_processing; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX assistant_one_processing ON public.assistant_messages USING btree (dialog_id) WHERE (status = 'processing'::text);

--
-- Name: assistant_client_drafts assistant_client_drafts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_client_drafts
    ADD CONSTRAINT assistant_client_drafts_pkey PRIMARY KEY (client_id);

--
-- Name: assistant_client_drafts assistant_client_drafts_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_client_drafts
    ADD CONSTRAINT assistant_client_drafts_dialog_id_org_id_fkey FOREIGN KEY (dialog_id, org_id) REFERENCES public.assistant_dialogs(id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_client_drafts assistant_client_drafts_message_id_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_client_drafts
    ADD CONSTRAINT assistant_client_drafts_message_id_dialog_id_org_id_fkey FOREIGN KEY (message_id, dialog_id, org_id) REFERENCES public.assistant_messages(id, dialog_id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_one_pending_draft; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX assistant_one_pending_draft ON public.assistant_client_drafts USING btree (dialog_id) WHERE (status = 'pending'::text);

--
-- Name: assistant_drafts_message; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX assistant_drafts_message ON public.assistant_client_drafts USING btree (message_id);

--
-- Name: client_card_sections client_card_sections_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_card_sections
    ADD CONSTRAINT client_card_sections_pkey PRIMARY KEY (org_id);

--
-- Name: client_card_sections client_card_sections_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_card_sections
    ADD CONSTRAINT client_card_sections_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: user_email_verifications user_email_verifications_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_email_verifications
    ADD CONSTRAINT user_email_verifications_pkey PRIMARY KEY (user_id);

--
-- Name: user_email_verifications user_email_verifications_token_hash_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_email_verifications
    ADD CONSTRAINT user_email_verifications_token_hash_key UNIQUE (token_hash);

--
-- Name: user_email_verifications user_email_verifications_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_email_verifications
    ADD CONSTRAINT user_email_verifications_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: user_email_verifications user_email_verifications_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_email_verifications
    ADD CONSTRAINT user_email_verifications_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: one_owner_per_org; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX one_owner_per_org ON public.employees USING btree (org_id) WHERE (is_owner = true);

--
-- Name: clients uq_clients_org_id; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.clients
    ADD CONSTRAINT uq_clients_org_id UNIQUE (org_id, id);

--
-- Name: branches uq_branches_org_id; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.branches
    ADD CONSTRAINT uq_branches_org_id UNIQUE (org_id, id);

--
-- Name: employees uq_employees_org_id; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.employees
    ADD CONSTRAINT uq_employees_org_id UNIQUE (org_id, id);

--
-- Name: cash_accounts cash_accounts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_accounts
    ADD CONSTRAINT cash_accounts_pkey PRIMARY KEY (id);

--
-- Name: cash_accounts cash_accounts_org_id_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_accounts
    ADD CONSTRAINT cash_accounts_org_id_id_key UNIQUE (org_id, id);

--
-- Name: cash_accounts cash_accounts_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_accounts
    ADD CONSTRAINT cash_accounts_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: cash_accounts cash_accounts_org_id_branch_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_accounts
    ADD CONSTRAINT cash_accounts_org_id_branch_id_fkey FOREIGN KEY (org_id, branch_id) REFERENCES public.branches(org_id, id);

--
-- Name: uq_cash_accounts_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_cash_accounts_name ON public.cash_accounts USING btree (org_id, lower((name)::text)) WHERE (NOT archived);

--
-- Name: cash_articles cash_articles_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_articles
    ADD CONSTRAINT cash_articles_pkey PRIMARY KEY (id);

--
-- Name: cash_articles cash_articles_org_id_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_articles
    ADD CONSTRAINT cash_articles_org_id_id_key UNIQUE (org_id, id);

--
-- Name: cash_articles cash_articles_org_id_system_code_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_articles
    ADD CONSTRAINT cash_articles_org_id_system_code_key UNIQUE (org_id, system_code);

--
-- Name: cash_articles cash_articles_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_articles
    ADD CONSTRAINT cash_articles_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: cash_articles cash_articles_org_id_parent_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.cash_articles
    ADD CONSTRAINT cash_articles_org_id_parent_id_fkey FOREIGN KEY (org_id, parent_id) REFERENCES public.cash_articles(org_id, id);

--
-- Name: uq_cash_articles_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_cash_articles_name ON public.cash_articles USING btree (org_id, parent_id, lower((name)::text)) NULLS NOT DISTINCT WHERE (NOT archived);

--
-- Name: sales sales_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_pkey PRIMARY KEY (id);

--
-- Name: sales sales_org_id_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_org_id_id_key UNIQUE (org_id, id);

--
-- Name: sales sales_org_id_id_client_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_org_id_id_client_id_key UNIQUE (org_id, id, client_id);

--
-- Name: sales sales_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: sales sales_org_id_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_org_id_client_id_fkey FOREIGN KEY (org_id, client_id) REFERENCES public.clients(org_id, id);

--
-- Name: sales sales_org_id_created_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_org_id_created_by_fkey FOREIGN KEY (org_id, created_by) REFERENCES public.employees(org_id, id);

--
-- Name: sales sales_org_id_cancelled_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sales
    ADD CONSTRAINT sales_org_id_cancelled_by_fkey FOREIGN KEY (org_id, cancelled_by) REFERENCES public.employees(org_id, id);

--
-- Name: idx_sales_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sales_client ON public.sales USING btree (org_id, client_id, sold_on DESC);

--
-- Name: sale_items sale_items_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sale_items
    ADD CONSTRAINT sale_items_pkey PRIMARY KEY (id);

--
-- Name: sale_items sale_items_sale_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sale_items
    ADD CONSTRAINT sale_items_sale_id_fkey FOREIGN KEY (sale_id) REFERENCES public.sales(id);

--
-- Name: idx_sale_items_sale; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_sale_items_sale ON public.sale_items USING btree (sale_id);

--
-- Name: memberships memberships_sale_item_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_sale_item_id_key UNIQUE (sale_item_id);

--
-- Name: memberships memberships_sale_item_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.memberships
    ADD CONSTRAINT memberships_sale_item_id_fkey FOREIGN KEY (sale_item_id) REFERENCES public.sale_items(id);

--
-- Name: ledger_accounts ledger_accounts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_pkey PRIMARY KEY (id);

--
-- Name: ledger_accounts ledger_accounts_org_id_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_org_id_id_key UNIQUE (org_id, id);

--
-- Name: ledger_accounts uq_ledger_account_owner; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT uq_ledger_account_owner UNIQUE NULLS NOT DISTINCT (org_id, kind, cash_account_id, client_id, sale_id, article_id);

--
-- Name: ledger_accounts ledger_accounts_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: ledger_accounts ledger_accounts_org_id_cash_account_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_org_id_cash_account_id_fkey FOREIGN KEY (org_id, cash_account_id) REFERENCES public.cash_accounts(org_id, id);

--
-- Name: ledger_accounts ledger_accounts_org_id_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_org_id_client_id_fkey FOREIGN KEY (org_id, client_id) REFERENCES public.clients(org_id, id);

--
-- Name: ledger_accounts ledger_accounts_org_id_sale_id_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_org_id_sale_id_client_id_fkey FOREIGN KEY (org_id, sale_id, client_id) REFERENCES public.sales(org_id, id, client_id);

--
-- Name: ledger_accounts ledger_accounts_org_id_article_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_accounts
    ADD CONSTRAINT ledger_accounts_org_id_article_id_fkey FOREIGN KEY (org_id, article_id) REFERENCES public.cash_articles(org_id, id);

--
-- Name: idx_ledger_accounts_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ledger_accounts_client ON public.ledger_accounts USING btree (org_id, client_id) WHERE (client_id IS NOT NULL);

--
-- Name: ledger_transactions ledger_transactions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_pkey PRIMARY KEY (id);

--
-- Name: ledger_transactions ledger_transactions_reverses_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_reverses_id_key UNIQUE (reverses_id);

--
-- Name: ledger_transactions ledger_transactions_org_id_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_org_id_id_key UNIQUE (org_id, id);

--
-- Name: ledger_transactions ledger_transactions_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: ledger_transactions ledger_transactions_org_id_sale_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_org_id_sale_id_fkey FOREIGN KEY (org_id, sale_id) REFERENCES public.sales(org_id, id);

--
-- Name: ledger_transactions ledger_transactions_org_id_reverses_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_org_id_reverses_id_fkey FOREIGN KEY (org_id, reverses_id) REFERENCES public.ledger_transactions(org_id, id);

--
-- Name: ledger_transactions ledger_transactions_org_id_counterparty_employee_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_org_id_counterparty_employee_id_fkey FOREIGN KEY (org_id, counterparty_employee_id) REFERENCES public.employees(org_id, id);

--
-- Name: ledger_transactions ledger_transactions_org_id_created_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_transactions
    ADD CONSTRAINT ledger_transactions_org_id_created_by_fkey FOREIGN KEY (org_id, created_by) REFERENCES public.employees(org_id, id);

--
-- Name: idx_ledger_transactions_date; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ledger_transactions_date ON public.ledger_transactions USING btree (org_id, occurred_on DESC, id DESC);

--
-- Name: idx_ledger_transactions_sale; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ledger_transactions_sale ON public.ledger_transactions USING btree (sale_id) WHERE (sale_id IS NOT NULL);

--
-- Name: ledger_postings ledger_postings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_postings
    ADD CONSTRAINT ledger_postings_pkey PRIMARY KEY (id);

--
-- Name: ledger_postings ledger_postings_transaction_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_postings
    ADD CONSTRAINT ledger_postings_transaction_id_fkey FOREIGN KEY (transaction_id) REFERENCES public.ledger_transactions(id);

--
-- Name: ledger_postings ledger_postings_account_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_postings
    ADD CONSTRAINT ledger_postings_account_id_fkey FOREIGN KEY (account_id) REFERENCES public.ledger_accounts(id);

--
-- Name: ledger_postings ledger_postings_article_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ledger_postings
    ADD CONSTRAINT ledger_postings_article_id_fkey FOREIGN KEY (article_id) REFERENCES public.cash_articles(id);

--
-- Name: idx_ledger_postings_transaction; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ledger_postings_transaction ON public.ledger_postings USING btree (transaction_id);

--
-- Name: ledger_transactions ledger_entry_balanced; Type: TRIGGER; Schema: public; Owner: -
--

CREATE CONSTRAINT TRIGGER ledger_entry_balanced AFTER INSERT ON public.ledger_transactions DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.check_ledger_entry();

--
-- Name: ledger_postings ledger_postings_balanced; Type: TRIGGER; Schema: public; Owner: -
--

CREATE CONSTRAINT TRIGGER ledger_postings_balanced AFTER INSERT ON public.ledger_postings DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.check_ledger_entry();

--
-- Name: ledger_transactions ledger_transactions_immutable; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER ledger_transactions_immutable BEFORE DELETE OR UPDATE ON public.ledger_transactions FOR EACH ROW EXECUTE FUNCTION public.reject_ledger_mutation();

--
-- Name: ledger_postings ledger_postings_immutable; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER ledger_postings_immutable BEFORE DELETE OR UPDATE ON public.ledger_postings FOR EACH ROW EXECUTE FUNCTION public.reject_ledger_mutation();

--
-- Name: ledger_accounts ledger_accounts_immutable; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER ledger_accounts_immutable BEFORE DELETE OR UPDATE ON public.ledger_accounts FOR EACH ROW EXECUTE FUNCTION public.reject_ledger_mutation();

--
-- Name: auth_sessions auth_sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.auth_sessions
    ADD CONSTRAINT auth_sessions_pkey PRIMARY KEY (id);

--
-- Name: auth_sessions auth_sessions_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.auth_sessions
    ADD CONSTRAINT auth_sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: auth_sessions auth_sessions_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.auth_sessions
    ADD CONSTRAINT auth_sessions_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: idx_auth_sessions_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_auth_sessions_user_id ON public.auth_sessions USING btree (user_id);

--
-- Name: employees_user_id_key; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX employees_user_id_key ON public.employees USING btree (user_id) WHERE (user_id IS NOT NULL);

--
-- Name: password_resets password_resets_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.password_resets
    ADD CONSTRAINT password_resets_pkey PRIMARY KEY (user_id);

--
-- Name: password_resets password_resets_token_hash_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.password_resets
    ADD CONSTRAINT password_resets_token_hash_key UNIQUE (token_hash);

--
-- Name: password_resets password_resets_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.password_resets
    ADD CONSTRAINT password_resets_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: uq_client_contacts_primary; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_client_contacts_primary ON public.client_contacts USING btree (client_id, type) WHERE is_primary;

--
-- Name: client_contacts ck_client_contacts_one_primary; Type: TRIGGER; Schema: public; Owner: -
--

CREATE CONSTRAINT TRIGGER ck_client_contacts_one_primary AFTER INSERT OR DELETE OR UPDATE ON public.client_contacts DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.client_contacts_one_primary();

--
-- Name: schedule_widgets schedule_widgets_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widgets
    ADD CONSTRAINT schedule_widgets_pkey PRIMARY KEY (id);

--
-- Name: schedule_widgets uq_schedule_widgets_public_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widgets
    ADD CONSTRAINT uq_schedule_widgets_public_key UNIQUE (public_key);

--
-- Name: schedule_widgets schedule_widgets_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widgets
    ADD CONSTRAINT schedule_widgets_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id);

--
-- Name: schedule_widgets schedule_widgets_branch_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widgets
    ADD CONSTRAINT schedule_widgets_branch_id_fkey FOREIGN KEY (branch_id) REFERENCES public.branches(id) ON DELETE CASCADE;

--
-- Name: idx_schedule_widgets_org_branch; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_schedule_widgets_org_branch ON public.schedule_widgets USING btree (org_id, branch_id);

--
-- Name: schedule_widget_excluded_groups schedule_widget_excluded_groups_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widget_excluded_groups
    ADD CONSTRAINT schedule_widget_excluded_groups_pkey PRIMARY KEY (widget_id, group_id);

--
-- Name: schedule_widget_excluded_groups schedule_widget_excluded_groups_widget_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widget_excluded_groups
    ADD CONSTRAINT schedule_widget_excluded_groups_widget_id_fkey FOREIGN KEY (widget_id) REFERENCES public.schedule_widgets(id) ON DELETE CASCADE;

--
-- Name: schedule_widget_excluded_groups schedule_widget_excluded_groups_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.schedule_widget_excluded_groups
    ADD CONSTRAINT schedule_widget_excluded_groups_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: assistant_import_sources assistant_import_sources_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_sources
    ADD CONSTRAINT assistant_import_sources_pkey PRIMARY KEY (id);

--
-- Name: assistant_import_sources assistant_import_sources_id_dialog_id_org_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_sources
    ADD CONSTRAINT assistant_import_sources_id_dialog_id_org_id_key UNIQUE (id, dialog_id, org_id);

--
-- Name: assistant_import_sources assistant_import_sources_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_sources
    ADD CONSTRAINT assistant_import_sources_dialog_id_org_id_fkey FOREIGN KEY (dialog_id, org_id) REFERENCES public.assistant_dialogs(id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_import_sources assistant_import_sources_message_id_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_sources
    ADD CONSTRAINT assistant_import_sources_message_id_dialog_id_org_id_fkey FOREIGN KEY (message_id, dialog_id, org_id) REFERENCES public.assistant_messages(id, dialog_id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_import_drafts assistant_import_drafts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_drafts
    ADD CONSTRAINT assistant_import_drafts_pkey PRIMARY KEY (id);

--
-- Name: assistant_import_drafts assistant_import_drafts_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_drafts
    ADD CONSTRAINT assistant_import_drafts_dialog_id_org_id_fkey FOREIGN KEY (dialog_id, org_id) REFERENCES public.assistant_dialogs(id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_import_drafts assistant_import_drafts_message_id_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_drafts
    ADD CONSTRAINT assistant_import_drafts_message_id_dialog_id_org_id_fkey FOREIGN KEY (message_id, dialog_id, org_id) REFERENCES public.assistant_messages(id, dialog_id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_import_drafts assistant_import_drafts_source_id_dialog_id_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.assistant_import_drafts
    ADD CONSTRAINT assistant_import_drafts_source_id_dialog_id_org_id_fkey FOREIGN KEY (source_id, dialog_id, org_id) REFERENCES public.assistant_import_sources(id, dialog_id, org_id) ON DELETE CASCADE;

--
-- Name: assistant_one_pending_import; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX assistant_one_pending_import ON public.assistant_import_drafts USING btree (dialog_id) WHERE (status = 'pending'::text);

--
-- Name: assistant_import_drafts_message; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX assistant_import_drafts_message ON public.assistant_import_drafts USING btree (message_id);

--
-- Name: assistant_client_drafts assistant_client_drafts_one_pending; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER assistant_client_drafts_one_pending BEFORE INSERT OR UPDATE OF status ON public.assistant_client_drafts FOR EACH ROW EXECUTE FUNCTION public.assistant_one_pending_card();

--
-- Name: assistant_import_drafts assistant_import_drafts_one_pending; Type: TRIGGER; Schema: public; Owner: -
--

CREATE TRIGGER assistant_import_drafts_one_pending BEFORE INSERT OR UPDATE OF status ON public.assistant_import_drafts FOR EACH ROW EXECUTE FUNCTION public.assistant_one_pending_card();

--
-- Name: idx_org_emails_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_org_emails_pending ON public.org_emails USING btree (next_attempt_at) WHERE ((status)::text = 'PENDING'::text);

--
-- Name: client_app_accounts client_app_accounts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_accounts
    ADD CONSTRAINT client_app_accounts_pkey PRIMARY KEY (id);

--
-- Name: client_app_accounts client_app_accounts_phone_digits_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_accounts
    ADD CONSTRAINT client_app_accounts_phone_digits_key UNIQUE (phone_digits);

--
-- Name: client_app_sessions client_app_sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_sessions
    ADD CONSTRAINT client_app_sessions_pkey PRIMARY KEY (id);

--
-- Name: client_app_sessions client_app_sessions_account_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_sessions
    ADD CONSTRAINT client_app_sessions_account_id_fkey FOREIGN KEY (account_id) REFERENCES public.client_app_accounts(id) ON DELETE CASCADE;

--
-- Name: idx_client_app_sessions_account_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_app_sessions_account_id ON public.client_app_sessions USING btree (account_id);

--
-- Name: client_app_codes client_app_codes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_codes
    ADD CONSTRAINT client_app_codes_pkey PRIMARY KEY (id);

--
-- Name: idx_client_app_codes_phone_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_app_codes_phone_created ON public.client_app_codes USING btree (phone_digits, created_at);

--
-- Name: client_app_access client_app_access_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_access
    ADD CONSTRAINT client_app_access_pkey PRIMARY KEY (id);

--
-- Name: client_app_access uq_client_app_access_org_client_phone; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_access
    ADD CONSTRAINT uq_client_app_access_org_client_phone UNIQUE (org_id, client_id, phone_digits);

--
-- Name: client_app_access client_app_access_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_access
    ADD CONSTRAINT client_app_access_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: client_app_access client_app_access_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_access
    ADD CONSTRAINT client_app_access_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: idx_client_app_access_phone; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_app_access_phone ON public.client_app_access USING btree (phone_digits);

--
-- Name: client_app_access client_app_access_not_me_task_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_access
    ADD CONSTRAINT client_app_access_not_me_task_id_fkey FOREIGN KEY (not_me_task_id) REFERENCES public.tasks(id) ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED;

--
-- Name: client_app_absence_notices client_app_absence_notices_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_absence_notices
    ADD CONSTRAINT client_app_absence_notices_pkey PRIMARY KEY (id);

--
-- Name: client_app_absence_notices client_app_absence_notices_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_absence_notices
    ADD CONSTRAINT client_app_absence_notices_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.sessions(id) ON DELETE CASCADE;

--
-- Name: client_app_absence_notices client_app_absence_notices_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_absence_notices
    ADD CONSTRAINT client_app_absence_notices_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: client_app_absence_notices client_app_absence_notices_access_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_absence_notices
    ADD CONSTRAINT client_app_absence_notices_access_id_fkey FOREIGN KEY (access_id) REFERENCES public.client_app_access(id) ON DELETE CASCADE;

--
-- Name: uq_client_app_absence_notices_session_client; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX uq_client_app_absence_notices_session_client ON public.client_app_absence_notices USING btree (session_id, client_id) WHERE (cancelled_at IS NULL);

--
-- Name: idx_client_app_absence_notices_client; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_app_absence_notices_client ON public.client_app_absence_notices USING btree (client_id);

--
-- Name: medical_certificate_settings medical_certificate_settings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.medical_certificate_settings
    ADD CONSTRAINT medical_certificate_settings_pkey PRIMARY KEY (org_id);

--
-- Name: medical_certificate_settings medical_certificate_settings_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.medical_certificate_settings
    ADD CONSTRAINT medical_certificate_settings_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: client_medical_certificates client_medical_certificates_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_medical_certificates
    ADD CONSTRAINT client_medical_certificates_pkey PRIMARY KEY (client_id);

--
-- Name: client_medical_certificates client_medical_certificates_client_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_medical_certificates
    ADD CONSTRAINT client_medical_certificates_client_id_fkey FOREIGN KEY (client_id) REFERENCES public.clients(id) ON DELETE CASCADE;

--
-- Name: client_medical_certificates client_medical_certificates_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_medical_certificates
    ADD CONSTRAINT client_medical_certificates_org_id_fkey FOREIGN KEY (org_id) REFERENCES public.organizations(id) ON DELETE CASCADE;

--
-- Name: client_medical_certificates client_medical_certificates_doc_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_medical_certificates
    ADD CONSTRAINT client_medical_certificates_doc_id_fkey FOREIGN KEY (doc_id) REFERENCES public.client_docs(id) ON DELETE SET NULL;

--
-- Name: client_medical_certificates client_medical_certificates_pending_upload_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_medical_certificates
    ADD CONSTRAINT client_medical_certificates_pending_upload_id_fkey FOREIGN KEY (pending_upload_id) REFERENCES public.uploads(id);

--
-- Name: client_medical_certificates client_medical_certificates_pending_task_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_medical_certificates
    ADD CONSTRAINT client_medical_certificates_pending_task_id_fkey FOREIGN KEY (pending_task_id) REFERENCES public.tasks(id) ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED;

--
-- Name: idx_client_medical_certificates_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_client_medical_certificates_org ON public.client_medical_certificates USING btree (org_id);

--
-- Name: uploads uploads_uploaded_by_client_account_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.uploads
    ADD CONSTRAINT uploads_uploaded_by_client_account_fkey FOREIGN KEY (uploaded_by_client_account) REFERENCES public.client_app_accounts(id);

--
-- Name: client_app_codes client_app_codes_charged_org_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.client_app_codes
    ADD CONSTRAINT client_app_codes_charged_org_id_fkey FOREIGN KEY (charged_org_id) REFERENCES public.organizations(id) ON DELETE SET NULL;

--
-- Name: client_app_codes ck_client_app_codes_channel_required; Type: CHECK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE public.client_app_codes
    ADD CONSTRAINT ck_client_app_codes_channel_required CHECK ((channel IS NOT NULL)) NOT VALID;

--
-- Name: idx_ledger_postings_account; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ledger_postings_account ON public.ledger_postings USING btree (account_id) INCLUDE (amount);

--
-- Name: login_failures login_failures_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.login_failures
    ADD CONSTRAINT login_failures_pkey PRIMARY KEY (login);

--
-- PostgreSQL database dump complete
--

