import { z } from "zod";

export const AtSchema = z.iso.datetime({ offset: true }).brand<"At">();
export type At = z.output<typeof AtSchema>;

export const ChangeOffSchema = z
  .object({
    type: z.literal("off"),
  })
  .readonly();
export type ChangeOff = z.output<typeof ChangeOffSchema>;

export const ChangeSmsSchema = z
  .object({
    type: z.literal("sms"),
    phone: z.string(),
  })
  .readonly();
export type ChangeSms = z.output<typeof ChangeSmsSchema>;

export const ChangeSchema = z.discriminatedUnion("type", [ChangeOffSchema, ChangeSmsSchema]);
export type Change = z.output<typeof ChangeSchema>;

export const DaySchema = z.iso.date().brand<"Day">();
export type Day = z.output<typeof DaySchema>;

export const ErrorResponseSchema = z
  .object({
    code: z.string(),
  })
  .readonly();
export type ErrorResponse = z.output<typeof ErrorResponseSchema>;

export const ItemIdSchema = z.uuid().brand<"ItemId">();
export type ItemId = z.output<typeof ItemIdSchema>;

export const SlugSchema = z.string().regex(/^[a-z\/]+$/).brand<"Slug">();
export type Slug = z.output<typeof SlugSchema>;

export const StatusSchema = z.enum(["ACTIVE", "ARCHIVED"]);
export type Status = z.output<typeof StatusSchema>;

export const TagSchema = z
  .object({
    name: z.string(),
    color: z.string(),
  })
  .readonly();
export type Tag = z.output<typeof TagSchema>;

export const ItemSchema = z
  .object({
    id: ItemIdSchema,
    ref: z.uuid().nullable(),
    slug: SlugSchema,
    note: z.string().max(10),
    stars: z.int32().min(1).max(5),
    count: z.int(),
    ratio: z.number(),
    day: DaySchema,
    at: AtSchema,
    time: z.iso.time(),
    status: StatusSchema,
    tags: z.array(TagSchema).readonly(),
    labels: z.record(z.string(), z.string()).readonly(),
    change: ChangeSchema,
    payload: z.json(),
  })
  .readonly();
export type Item = z.output<typeof ItemSchema>;

export const ItemListSchema = z
  .object({
    items: z.array(ItemSchema).readonly(),
  })
  .readonly();
export type ItemList = z.output<typeof ItemListSchema>;

export const PeriodSchema = z.enum(["last-month", "30d"]);
export type Period = z.output<typeof PeriodSchema>;

export const ItemQuerySchema = z
  .object({
    status: StatusSchema.optional(),
    period: PeriodSchema.nullable().optional(),
    limit: z.int32().optional(),
  })
  .readonly();
export type ItemQuery = z.output<typeof ItemQuerySchema>;

export const TagInputSchema = z
  .object({
    name: z.string(),
    color: z.string().optional(),
  })
  .readonly();
export type TagInput = z.output<typeof TagInputSchema>;

export const SaveItemSchema = z
  .object({
    id: ItemIdSchema,
    tags: z.array(TagInputSchema).readonly().optional(),
    change: ChangeSchema,
  })
  .readonly();
export type SaveItem = z.output<typeof SaveItemSchema>;

/** Все эндпоинты API: путь без префикса → метод, формат запроса и ответа. */
export const endpoints = {
  "api/items/detail": {
    method: "GET",
    in: "query",
    request: z.object({ id: ItemIdSchema, day: DaySchema.nullable().optional() }).readonly(),
    out: "json",
    response: ItemSchema,
  },
  "api/items/export": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "file",
    response: z.instanceof(Blob),
  },
  "api/items/list": {
    method: "POST",
    in: "body",
    request: ItemQuerySchema,
    out: "json",
    response: ItemListSchema,
  },
  "api/items/save": {
    method: "POST",
    in: "body",
    request: SaveItemSchema,
    out: "empty",
    response: z.undefined(),
  },
  "api/items/upload": {
    method: "POST",
    in: "multipart",
    request: z.object({ itemId: ItemIdSchema, note: z.string().optional(), file: z.instanceof(Blob) }).readonly(),
    out: "json",
    response: ItemSchema,
  },
  "api/items/{id}/archive": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
} as const;
