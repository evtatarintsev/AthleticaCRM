import type { ApiClient, ApiResult, ResponseOf } from "./client";

/** Загружает файл [file] в хранилище. */
export function uploadFile(api: ApiClient, file: File): Promise<ApiResult<ResponseOf<"upload">>> {
  return api.call("upload", { file });
}
