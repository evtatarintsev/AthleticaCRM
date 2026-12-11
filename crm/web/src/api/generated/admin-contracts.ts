// Сгенерировано эмиттером typespec-zod-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `npm run contracts`.

import { z } from "zod";

export const AdminActionSchema = z.enum(["CREDIT", "DEBIT", "SEED", "RESET_PASSWORD", "RETRY_FAILED"]);
export type AdminAction = z.output<typeof AdminActionSchema>;

export const CurrencySchema = z.enum(["RUB", "USD", "EUR", "KZT", "BYN", "UAH"]);
export type Currency = z.output<typeof CurrencySchema>;

export const AdminAdjustmentSchema = z
  .object({
    currency: CurrencySchema,
    amount: z.string(),
    description: z.string(),
    before: z.string(),
    after: z.string(),
  })
  .readonly();
export type AdminAdjustment = z.output<typeof AdminAdjustmentSchema>;

export const AdminAdjustmentConfirmationSchema = z
  .object({
    amount: z.int(),
    description: z.string(),
    key: z.uuid(),
    currency: CurrencySchema,
    before: z.string(),
  })
  .readonly();
export type AdminAdjustmentConfirmation = z.output<typeof AdminAdjustmentConfirmationSchema>;

export const AdminAdjustmentInputSchema = z
  .object({
    amount: z.int(),
    description: z.string(),
  })
  .readonly();
export type AdminAdjustmentInput = z.output<typeof AdminAdjustmentInputSchema>;

export const AdminRetryScopeSchema = z.enum(["EVENT", "ORGANIZATION", "PLATFORM"]);
export type AdminRetryScope = z.output<typeof AdminRetryScopeSchema>;

export const OrgIdSchema = z.uuid().brand<"OrgId">();
export type OrgId = z.output<typeof OrgIdSchema>;

export const AdminRetryResultSchema = z
  .object({
    scope: AdminRetryScopeSchema,
    orgId: OrgIdSchema.nullable(),
    eventId: z.uuid().nullable(),
    count: z.int(),
  })
  .readonly();
export type AdminRetryResult = z.output<typeof AdminRetryResultSchema>;

export const AdminSeedResultSchema = z
  .object({
    clients: z.int(),
    groups: z.int(),
    sessions: z.int(),
    sales: z.int(),
  })
  .readonly();
export type AdminSeedResult = z.output<typeof AdminSeedResultSchema>;

export const AdminTargetKindSchema = z.enum(["ORGANIZATION", "USER", "EVENT", "PLATFORM", "UNKNOWN"]);
export type AdminTargetKind = z.output<typeof AdminTargetKindSchema>;

export const InstantSchema = z.iso.datetime({ offset: true }).brand<"Instant">();
export type Instant = z.output<typeof InstantSchema>;

export const UserIdSchema = z.uuid().brand<"UserId">();
export type UserId = z.output<typeof UserIdSchema>;

export const AdminAuditEntrySchema = z
  .object({
    id: z.uuid(),
    time: InstantSchema,
    operator: z.string(),
    action: AdminActionSchema,
    target: AdminTargetKindSchema,
    orgId: OrgIdSchema.nullable(),
    userId: UserIdSchema.nullable(),
    login: z.string().nullable(),
    eventId: z.uuid().nullable(),
    succeeded: z.boolean(),
    reason: z.string().nullable(),
    adjustment: AdminAdjustmentSchema.nullable(),
    demo: AdminSeedResultSchema.nullable(),
    retry: AdminRetryResultSchema.nullable(),
  })
  .readonly();
export type AdminAuditEntry = z.output<typeof AdminAuditEntrySchema>;

export const AdminDemoProfileSchema = z.enum(["SMALL", "MEDIUM", "LARGE"]);
export type AdminDemoProfile = z.output<typeof AdminDemoProfileSchema>;

export const AdminOrganizationSchema = z
  .object({
    id: OrgIdSchema,
    name: z.string(),
    ownerLogin: z.string().nullable(),
    currency: CurrencySchema,
    balance: z.string(),
  })
  .readonly();
export type AdminOrganization = z.output<typeof AdminOrganizationSchema>;

export const AdminPasswordInputSchema = z
  .object({
    password: z.string(),
    confirmation: z.string(),
  })
  .readonly();
export type AdminPasswordInput = z.output<typeof AdminPasswordInputSchema>;

export const AdminRetryConfirmationSchema = z
  .object({
    scope: AdminRetryScopeSchema,
    orgId: OrgIdSchema.optional(),
    eventId: z.uuid().optional(),
    confirmation: z.string(),
  })
  .readonly();
export type AdminRetryConfirmation = z.output<typeof AdminRetryConfirmationSchema>;

export const AdminRetryInputSchema = z
  .object({
    scope: AdminRetryScopeSchema,
    orgId: OrgIdSchema.optional(),
    eventId: z.uuid().optional(),
  })
  .readonly();
export type AdminRetryInput = z.output<typeof AdminRetryInputSchema>;

export const AdminRetryPreviewSchema = z
  .object({
    scope: AdminRetryScopeSchema,
    orgId: OrgIdSchema.nullable(),
    eventId: z.uuid().nullable(),
    count: z.int(),
    confirmation: z.string(),
  })
  .readonly();
export type AdminRetryPreview = z.output<typeof AdminRetryPreviewSchema>;

export const AdminSeedInputSchema = z
  .object({
    profile: AdminDemoProfileSchema.optional(),
    seed: z.int32().optional(),
  })
  .readonly();
export type AdminSeedInput = z.output<typeof AdminSeedInputSchema>;

export const AdminStatsSchema = z
  .object({
    total: z.int(),
    recent: z.int(),
    negative: z.int(),
  })
  .readonly();
export type AdminStats = z.output<typeof AdminStatsSchema>;

export const AdminUserSchema = z
  .object({
    id: UserIdSchema,
    login: z.string(),
  })
  .readonly();
export type AdminUser = z.output<typeof AdminUserSchema>;

export const FieldErrorSchema = z
  .object({
    name: z.string(),
    error: z.string(),
  })
  .readonly();
export type FieldError = z.output<typeof FieldErrorSchema>;

export const ErrorResponseSchema = z
  .object({
    code: z.string(),
    message: z.string(),
    fields: z.array(FieldErrorSchema).readonly().nullable(),
  })
  .readonly();
export type ErrorResponse = z.output<typeof ErrorResponseSchema>;

/** Все эндпоинты API: путь без префикса → метод, формат запроса и ответа. */
export const endpoints = {
  "platform-admin/audit": {
    method: "GET",
    in: "query",
    request: z.object({ operator: z.string().optional(), orgId: OrgIdSchema.optional(), user: z.string().optional(), action: AdminActionSchema.optional(), before: z.uuid().optional() }).readonly(),
    out: "json",
    response: z.array(AdminAuditEntrySchema).readonly(),
  },
  "platform-admin/balance/credit": {
    method: "POST",
    in: "body",
    request: AdminAdjustmentConfirmationSchema,
    out: "json",
    response: AdminAdjustmentSchema,
  },
  "platform-admin/balance/debit": {
    method: "POST",
    in: "body",
    request: AdminAdjustmentConfirmationSchema,
    out: "json",
    response: AdminAdjustmentSchema,
  },
  "platform-admin/balance/preview": {
    method: "POST",
    in: "body",
    request: AdminAdjustmentInputSchema,
    out: "json",
    response: AdminAdjustmentSchema,
  },
  "platform-admin/events/preview": {
    method: "POST",
    in: "body",
    request: AdminRetryInputSchema,
    out: "json",
    response: AdminRetryPreviewSchema,
  },
  "platform-admin/events/retry": {
    method: "POST",
    in: "body",
    request: AdminRetryConfirmationSchema,
    out: "json",
    response: AdminRetryResultSchema,
  },
  "platform-admin/organization": {
    method: "GET",
    in: "query",
    request: z.object({ orgId: OrgIdSchema }).readonly(),
    out: "json",
    response: AdminOrganizationSchema,
  },
  "platform-admin/organization/seed": {
    method: "POST",
    in: "body",
    request: AdminSeedInputSchema,
    out: "json",
    response: AdminSeedResultSchema,
  },
  "platform-admin/organizations": {
    method: "GET",
    in: "query",
    request: z.object({ q: z.string().optional(), negative: z.boolean().optional() }).readonly(),
    out: "json",
    response: z.array(AdminOrganizationSchema).readonly(),
  },
  "platform-admin/stats": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AdminStatsSchema,
  },
  "platform-admin/user": {
    method: "GET",
    in: "query",
    request: z.object({ login: z.string() }).readonly(),
    out: "json",
    response: AdminUserSchema,
  },
  "platform-admin/user/reset-password": {
    method: "POST",
    in: "body",
    request: AdminPasswordInputSchema,
    out: "empty",
    response: z.undefined(),
  },
} as const;
