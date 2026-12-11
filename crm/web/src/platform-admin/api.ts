import { z } from "zod";
import type { ApiResult } from "../api/client";
import { endpoints, ErrorResponseSchema } from "../api/generated/admin-contracts";
import { unwrap } from "../query/apiFailure";

type Path = keyof typeof endpoints;
type Params = Readonly<Record<string, string | boolean | undefined>>;

/** Контракт, JSON и ошибки административного запроса. */
async function request(
  path: Path,
  params: Params | undefined,
  payload: unknown,
): Promise<ApiResult<unknown>> {
  const definition = endpoints[path];
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params ?? {})) {
    if (value !== undefined) {
      query.set(key, String(value));
    }
  }
  const suffix = query.size > 0 ? `?${query.toString()}` : "";
  try {
    const response = await fetch(`/api/${path}${suffix}`, {
      method: definition.method,
      credentials: "same-origin",
      redirect: "error",
      ...(payload === undefined
        ? {}
        : { headers: { "Content-Type": "application/json" }, body: JSON.stringify(payload) }),
    });
    if (response.status === 401) {
      return { ok: false, error: { kind: "unauthenticated" } };
    }
    if (response.status >= 500) {
      return { ok: false, error: { kind: "unavailable" } };
    }
    const body: unknown =
      response.ok && definition.out === "empty"
        ? undefined
        : await response.json().catch(() => undefined);
    if (!response.ok) {
      const parsed = ErrorResponseSchema.safeParse(body);
      return {
        ok: false,
        error: {
          kind: "business",
          status: response.status,
          code: parsed.success ? parsed.data.code : "HTTP_ERROR",
          message: parsed.success ? parsed.data.message : "",
        },
      };
    }
    const decoded = z.safeParse(definition.response, body);
    if (!decoded.success) {
      return {
        ok: false,
        error: {
          kind: "contract",
          endpoint: path,
          issues: decoded.error.issues.map((issue) => issue.path.join(".")),
        },
      };
    }
    return { ok: true, value: decoded.data };
  } catch {
    return { ok: false, error: { kind: "unavailable" } };
  }
}

/** Адаптер сгенерированного контракта для запросов TanStack Query. */
export function adminApi<P extends Path>(
  path: P,
  params?: Params,
  payload?: z.input<(typeof endpoints)[P]["request"]>,
): Promise<z.output<(typeof endpoints)[P]["response"]>>;
export async function adminApi(path: Path, params?: Params, payload?: unknown): Promise<unknown> {
  return unwrap(await request(path, params, payload));
}
