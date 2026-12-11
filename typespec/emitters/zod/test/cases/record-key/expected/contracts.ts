import { z } from "zod";

export const LayoutSchema = z
  .object({
    positions: z.record(z.uuid(), z.int32()).readonly(),
    overrides: z.record(z.uuid(), z.int32()).readonly().nullable(),
  })
  .readonly();
export type Layout = z.output<typeof LayoutSchema>;

/** Все эндпоинты API: путь без префикса → метод, формат запроса и ответа. */
export const endpoints = {
  "layout": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: LayoutSchema,
  },
} as const;
