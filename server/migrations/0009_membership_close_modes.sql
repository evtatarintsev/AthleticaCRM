UPDATE memberships SET close_mode = 'MANUAL' WHERE close_mode = 'ON_EXPIRY';

-- История выдачи использует тот же публичный тип режима, что и абонемент.
UPDATE membership_events
   SET payload = jsonb_set(payload, '{closeMode}', '"MANUAL"')
 WHERE kind = 'ISSUED' AND payload->>'closeMode' = 'ON_EXPIRY';

ALTER TABLE memberships
    DROP CONSTRAINT chk_memberships_close_mode,
    ADD CONSTRAINT chk_memberships_close_mode CHECK (close_mode IN ('MANUAL', 'ON_LAST_SESSION'));
