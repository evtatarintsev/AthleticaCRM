import { expect, type APIRequestContext } from "@playwright/test";
import { z } from "zod";
import { endpoints } from "../../crm/web/src/api/generated/contracts";

/** Все эндпоинты API из сгенерированного манифеста веб-клиента. */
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
 * Поддерживает тело JSON и query; multipart — через `request.post` напрямую.
 */
export function call<P extends EndpointPath>(
  request: APIRequestContext,
  path: P,
  data: RequestOf<P>,
): Promise<ResponseOf<P>>;
export async function call(
  request: APIRequestContext,
  path: EndpointPath,
  data: unknown,
): Promise<unknown> {
  const definition = endpoints[path];
  const response = await send(request, path, data);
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
): Promise<ApiRefusal>;
export async function callError(
  request: APIRequestContext,
  path: EndpointPath,
  data: unknown,
): Promise<ApiRefusal> {
  const response = await send(request, path, data);
  const text = await response.text();
  expect(response.status(), `${path} ожидался отказ: ${text}`).not.toBe(200);
  const contentType = (response.headers()["content-type"] ?? "").split(";")[0] ?? "";
  let code: string | null = null;
  if (contentType === "application/json") {
    code = z.parse(ErrorBodySchema, JSON.parse(text)).code;
  }
  return { status: response.status(), contentType, code };
}

/** Отправляет запрос эндпоинта [path] с данными [data] так, как их кодирует веб-клиент. */
async function send(request: APIRequestContext, path: EndpointPath, data: unknown) {
  const definition = endpoints[path];
  const url = `/api/${path}`;
  return definition.in === "query"
    ? request.fetch(url, { method: definition.method, params: queryParams(data) })
    : request.fetch(url, {
        method: definition.method,
        ...(definition.in === "body" ? { data } : {}),
      });
}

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
