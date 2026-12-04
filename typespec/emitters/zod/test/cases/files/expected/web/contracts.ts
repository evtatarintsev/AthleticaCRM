// generated, do not edit

import { z } from "zod";

export const PingSchema = z
  .object({
    at: z.iso.datetime({ offset: true }),
  })
  .readonly();
export type Ping = z.output<typeof PingSchema>;

export const SharedSchema = z
  .object({
    id: z.string(),
  })
  .readonly();
export type Shared = z.output<typeof SharedSchema>;

/** Все эндпоинты API: путь без префикса → метод, формат запроса и ответа. */
export const endpoints = {
  "admin/ping": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: PingSchema,
  },
  "admin/shared": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: SharedSchema,
  },
} as const;
