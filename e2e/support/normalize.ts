/**
 * Нормализация ответов API для снимков сценариев (design изменения openspec `regression-suite`, решение 2):
 * то, что меняется от прогона к прогону (id, технические метки времени, токены, ссылки, адреса
 * `uniqueEmail`, IP раннера в сети стенда), заменяется метками, а бизнес-даты и порядок элементов массивов сохраняются.
 */

/** Метки значений одного сценария: одно и то же значение всюду получает одну метку. */
export interface Labels {
  /** Метки UUID по порядку первого появления. */
  readonly ids: Map<string, string>;
  /** Метки адресов `uniqueEmail` по порядку первого появления. */
  readonly emails: Map<string, string>;
  /** Метки случайных номеров `randomPhone` по порядку первого появления. */
  readonly phones: Map<string, string>;
}

/** Пустой набор меток для нового сценария. */
export function newLabels(): Labels {
  return { ids: new Map(), emails: new Map(), phones: new Map() };
}

/**
 * Поля `*At`, которые несут бизнес-смысл и остаются в снимке как есть. Пополняется, когда сценарию
 * нужна такая дата; технические `createdAt`, `updatedAt` и прочие `*At` заменяются на `<ts>`.
 */
const BUSINESS_TIME_FIELDS = new Set<string>([]);

/** Поля с токенами, хешами и подписями: значение заменяется на `<token>`. */
const TOKEN_FIELDS = new Set([
  "token",
  "accessToken",
  "refreshToken",
  "hash",
  "signature",
  "secret",
  "publicKey",
]);

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi;
const UNIQUE_EMAIL =
  /[a-z0-9-]+-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}@e2e\.test/gi;
/** Случайный номер `randomPhone` (`support/cabinet.ts`) — с плюсом или без: `7900` и семь цифр. */
const RANDOM_PHONE = /(?<![\d-])\+?(7900\d{7})(?!\d)/g;
const HTTP_URL = /^https?:\/\//;

/** Нормализованная копия [value] с метками из [labels]; [labels] пополняется новыми значениями. */
export function normalize(value: unknown, labels: Labels): unknown {
  return normalizeValue(value, undefined, labels);
}

/** Нормализует [value] поля [key] (у элементов массива и корня ключа нет). */
function normalizeValue(value: unknown, key: string | undefined, labels: Labels): unknown {
  if (Array.isArray(value)) {
    return value.map((item: unknown) => normalizeValue(item, undefined, labels));
  }
  if (typeof value === "object" && value !== null) {
    return Object.fromEntries(
      Object.entries(value).map(([field, item]) => [field, normalizeValue(item, field, labels)]),
    );
  }
  if (typeof value !== "string" || value === "") {
    return value;
  }
  if (key !== undefined && TOKEN_FIELDS.has(key)) {
    return "<token>";
  }
  if (key === "ip") {
    return "<ip>";
  }
  // цвет занятия выводится из id группы или дисциплины и меняется вместе с ним
  if (key === "colorKey") {
    return "<color>";
  }
  if (key !== undefined && key.endsWith("At") && !BUSINESS_TIME_FIELDS.has(key)) {
    return "<ts>";
  }
  if (HTTP_URL.test(value)) {
    return "<url>";
  }
  return value
    .replace(UNIQUE_EMAIL, (email) => label(labels.emails, email.toLowerCase(), "email"))
    .replace(UUID, (id) => label(labels.ids, id.toLowerCase(), "id"))
    .replace(RANDOM_PHONE, (_, digits: string) => label(labels.phones, digits, "phone"));
}

/** Метка значения [value] в [known]: существующая или новая `<[kind]:N>`. */
function label(known: Map<string, string>, value: string, kind: string): string {
  const existing = known.get(value);
  if (existing !== undefined) {
    return existing;
  }
  const created = `<${kind}:${String(known.size + 1)}>`;
  known.set(value, created);
  return created;
}
