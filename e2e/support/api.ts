import { setTimeout as sleep } from "node:timers/promises";
import { expect, type APIRequestContext } from "@playwright/test";
import { z } from "zod";
import { endpoints as cabinetEndpoints } from "../../cabinet/web/src/api/generated/contracts";
import { endpoints as crmEndpoints } from "../../crm/web/src/api/generated/contracts";
import { parseCsv } from "./csv";

/**
 * Все эндпоинты API из сгенерированных манифестов CRM и кабинета клиента: пути не пересекаются
 * (`client-app/*` — только кабинет). Эндпоинты кабинета вызываются с хоста кабинета (`support/cabinet.ts`).
 */
const endpoints = { ...crmEndpoints, ...cabinetEndpoints };

/** Все эндпоинты API. */
type Endpoints = typeof endpoints;

/** Путь эндпоинта без префикса `/api/`, например `"clients/list"`. */
export type EndpointPath = keyof Endpoints;

/** Данные запроса эндпоинта [P] до кодирования схемой. */
export type RequestOf<P extends EndpointPath> = z.input<Endpoints[P]["request"]>;

/** Декодированный ответ эндпоинта [P]. */
export type ResponseOf<P extends EndpointPath> = z.output<Endpoints[P]["response"]>;

/**
 * Вызывает эндпоинт [path] с данными [data] от имени сессии [request], ожидает 200
 * и декодирует ответ схемой того же эндпоинта: расхождение контракта со стендом — падение теста.
 * Поддерживает тело JSON и query; multipart — через `request.post` напрямую. [params] — параметры пути,
 * например `{ id }` для `sessions/{id}/cancel`.
 */
export function call<P extends EndpointPath>(
  request: APIRequestContext,
  path: P,
  data: RequestOf<P>,
  params?: PathParams,
): Promise<ResponseOf<P>>;
export async function call(
  request: APIRequestContext,
  path: EndpointPath,
  data: unknown,
  params: PathParams = {},
): Promise<unknown> {
  const definition = endpoints[path];
  const response = await send(request, path, data, params);
  const text = await response.text();
  expect(response.status(), `${path}: ${text}`).toBe(200);
  if (definition.out !== "json") {
    return undefined;
  }
  const payload: unknown = text === "" ? undefined : JSON.parse(text);
  // Сервер опускает ложный emailVerificationPending; crm/web/src/api/client.ts дополняет его так же.
  return z.parse(
    definition.response,
    path === "auth/me" && typeof payload === "object" && payload !== null
      ? { emailVerificationPending: false, ...payload }
      : payload,
  );
}

/** Отказ API: HTTP-статус, тип содержимого и код ошибки (`null`, если тело — не `ErrorResponse`). */
export interface ApiRefusal {
  /** HTTP-статус ответа. */
  readonly status: number;
  /** Тип содержимого ответа без параметров, например `application/json`. */
  readonly contentType: string;
  /** Код ошибки из тела `ErrorResponse` или `null`, если тело — не JSON (например, 401). */
  readonly code: string | null;
}

/** Тело ошибки сервера: нужен только код. */
const ErrorBodySchema = z.object({ code: z.string() });

/**
 * Вызывает эндпоинт [path] с данными [data], как [call], но ожидает отказ: на 200 тест падает.
 * Для негативных путей сценариев — статус и код ошибки входят в проверку.
 */
export function callError<P extends EndpointPath>(
  request: APIRequestContext,
  path: P,
  data: RequestOf<P>,
  params?: PathParams,
): Promise<ApiRefusal>;
export async function callError(
  request: APIRequestContext,
  path: EndpointPath,
  data: unknown,
  params: PathParams = {},
): Promise<ApiRefusal> {
  const response = await send(request, path, data, params);
  const text = await response.text();
  expect(response.status(), `${path} ожидался отказ: ${text}`).not.toBe(200);
  const contentType = (response.headers()["content-type"] ?? "").split(";")[0] ?? "";
  let code: string | null = null;
  if (contentType === "application/json") {
    code = z.parse(ErrorBodySchema, JSON.parse(text)).code;
  }
  return { status: response.status(), contentType, code };
}

/** Выгрузка: тип содержимого и строки разобранного CSV (первая — заголовок). */
export interface Download {
  /** Тип содержимого без параметров. */
  readonly contentType: string;
  /** Строки CSV без BOM; для XLSX — пусто. */
  readonly rows: readonly (readonly string[])[];
  /** Размер файла в байтах. */
  readonly size: number;
}

/**
 * Скачивает выгрузку эндпоинта [path] с данными [data] в формате [format] (query `format`),
 * ожидает 200. CSV разбирается в строки для снимка; XLSX — только тип и размер.
 * shortcut: содержимое XLSX не разбирается, нужен парсер XLSX — когда выгрузки разойдутся по формату.
 */
export async function download(
  request: APIRequestContext,
  path:
    | "clients/export"
    | "finance/journal/export"
    | "finance/cash-flow/export"
    | "reports/table/export",
  data: unknown,
  format: "csv" | "xlsx" = "csv",
): Promise<Download> {
  const response = await request.post(`/api/${path}`, { data, params: { format } });
  const body = await response.body();
  expect(response.status(), `${path}: ${body.toString()}`).toBe(200);
  const contentType = (response.headers()["content-type"] ?? "").split(";")[0] ?? "";
  const rows = format === "csv" ? parseCsv(body.toString("utf8").replace(/^\uFEFF/, "")) : [];
  return { contentType, rows, size: body.length };
}

/** Параметры пути эндпоинта: имя из `{…}` в пути → значение. */
export type PathParams = Readonly<Record<string, string>>;

/**
 * Отправляет запрос эндпоинта [path] с данными [data] и параметрами пути [params] так, как их кодирует
 * веб-клиент.
 */
async function send(
  request: APIRequestContext,
  path: EndpointPath,
  data: unknown,
  params: PathParams = {},
) {
  const definition = endpoints[path];
  const url = `/api/${path.replace(/\{(\w+)\}/g, (_, name: string) => params[name] ?? "")}`;
  const fetch = () =>
    definition.in === "query"
      ? request.fetch(url, { method: definition.method, params: queryParams(data) })
      : request.fetch(url, {
          method: definition.method,
          ...(definition.in === "body" ? { data } : {}),
        });
  // Вход в кабинет nginx ограничивает по IP, а у раннера один IP: отказ 429 пережидается, а не проверяется.
  for (let attempt = 0; attempt < THROTTLE_RETRIES; attempt++) {
    const response = await fetch();
    if (response.status() !== 429) {
      return response;
    }
    await sleep(THROTTLE_WAIT_MS);
  }
  return fetch();
}

/** Сколько раз пережидается ответ 429 лимита nginx. */
const THROTTLE_RETRIES = 20;

/** Пауза перед повтором после 429: самый строгий лимит nginx — 10 запросов в минуту. */
const THROTTLE_WAIT_MS = 6_000;

/** Плоские query-параметры из [data], как их кодирует веб-клиент. */
function queryParams(data: unknown): Record<string, string | number | boolean> {
  const params: Record<string, string | number | boolean> = {};
  if (typeof data === "object" && data !== null) {
    Object.entries(data).forEach(([key, value]) => {
      if (typeof value === "string" || typeof value === "number" || typeof value === "boolean") {
        params[key] = value;
      }
    });
  }
  return params;
}
