--liquibase formatted sql

--changeset dev:0097-organizations-timezone-check splitStatements:false
-- Пояс организации подставляется в AT TIME ZONE, поэтому его должна знать база, а не только JVM:
-- их tzdata обновляются независимо.
CREATE FUNCTION is_known_timezone(tz text) RETURNS boolean
LANGUAGE plpgsql STABLE AS $$
BEGIN
    PERFORM now() AT TIME ZONE tz;
    RETURN true;
EXCEPTION WHEN invalid_parameter_value THEN
    RETURN false;
END
$$;

ALTER TABLE organizations ADD CONSTRAINT ck_organizations_timezone CHECK (is_known_timezone(timezone));
--rollback ALTER TABLE organizations DROP CONSTRAINT ck_organizations_timezone;
--rollback DROP FUNCTION is_known_timezone(text);
