import pg from "pg";

/**
 * Прямой доступ к Postgres стенда — только там, где интерфейс и API бессильны: код входа не достать
 * из Telegram. Подключение — из переменных `PG*` раннера (оверлей стенда).
 */
async function withDb<T>(block: (client: pg.Client) => Promise<T>): Promise<T> {
  const client = new pg.Client();
  await client.connect();
  try {
    return await block(client);
  } finally {
    await client.end();
  }
}

/** Включает кабинет организации [companyName] без настроек в интерфейсе. */
export async function enableCabinet(companyName: string): Promise<void> {
  await withDb((client) =>
    client.query("UPDATE organizations SET client_app_enabled = true WHERE name = $1", [
      companyName,
    ]),
  );
}

/**
 * Заменяет хэш последнего кода в Telegram номера [phoneDigits] на хэш известного кода [code]: SHA-256 от
 * идентификатора строки и кода, как на сервере. Строки звонков без кода не трогает.
 */
export async function setKnownCode(phoneDigits: string, code: string): Promise<void> {
  const updated = await withDb((client) =>
    client.query(
      `UPDATE client_app_codes SET code_hash = encode(sha256(convert_to(id::text || $2, 'UTF8')), 'hex')
       WHERE id = (SELECT id FROM client_app_codes WHERE phone_digits = $1 AND code_hash IS NOT NULL ORDER BY created_at DESC LIMIT 1)`,
      [phoneDigits, code],
    ),
  );
  if (updated.rowCount !== 1) {
    throw new Error(`Код для номера ${phoneDigits} не найден`);
  }
}

/** Добавляет неуспешное событие для сценария возврата в очередь. */
export async function insertFailedAdminEvent(orgId: string): Promise<string> {
  const result = await withDb((client) =>
    client.query<{ readonly id: string }>(
      `INSERT INTO domain_events (id, org_id, event_type, payload, failed_at)
       VALUES (uuidv7(), $1, 'AdminRehearsal', '{}', CURRENT_TIMESTAMP) RETURNING id`,
      [orgId],
    ),
  );
  const id = result.rows[0]?.id;
  if (id === undefined) {
    throw new Error("Событие для репетиции не создано");
  }
  return id;
}
