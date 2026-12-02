// Сгенерировано задачей :server:generateWebContracts из маршрутов сервера и схем shared.
// Не редактировать вручную: после изменения схем выполните `npm run contracts`.

import { z } from "zod";

export const AttendancePresenceSchema = z.enum(["PRESENT", "ABSENT"]);
export type AttendancePresence = z.output<typeof AttendancePresenceSchema>;

export const ClientIdSchema = z.uuid().brand<"ClientId">();
export type ClientId = z.output<typeof ClientIdSchema>;

export const OrgIdSchema = z.uuid().brand<"OrgId">();
export type OrgId = z.output<typeof OrgIdSchema>;

export const SessionIdSchema = z.uuid().brand<"SessionId">();
export type SessionId = z.output<typeof SessionIdSchema>;

export const ClientAppAbsenceNoticeRequestSchema = z
  .object({
    orgId: OrgIdSchema,
    clientId: ClientIdSchema,
    sessionId: SessionIdSchema,
  })
  .readonly();
export type ClientAppAbsenceNoticeRequest = z.output<typeof ClientAppAbsenceNoticeRequestSchema>;

export const LocalDateSchema = z.iso.date().brand<"LocalDate">();
export type LocalDate = z.output<typeof LocalDateSchema>;

export const LedgerTransactionIdSchema = z.uuid().brand<"LedgerTransactionId">();
export type LedgerTransactionId = z.output<typeof LedgerTransactionIdSchema>;

export const LedgerKindSchema = z.enum(["SALE", "SALE_RETURN", "PAYMENT", "PAYOUT", "ADJUSTMENT", "INCOME", "EXPENSE", "TRANSFER", "OPENING", "REVERSAL"]);
export type LedgerKind = z.output<typeof LedgerKindSchema>;

export const CurrencySchema = z.enum(["RUB", "USD", "EUR", "KZT", "BYN", "UAH"]);
export type Currency = z.output<typeof CurrencySchema>;

export const MoneySchema = z
  .object({
    minorUnits: z.int(),
    currency: CurrencySchema,
  })
  .readonly();
export type Money = z.output<typeof MoneySchema>;

export const ClientAppBalanceEntrySchemaSchema = z
  .object({
    id: LedgerTransactionIdSchema,
    occurredOn: LocalDateSchema,
    kind: LedgerKindSchema,
    amount: MoneySchema,
  })
  .readonly();
export type ClientAppBalanceEntrySchema = z.output<typeof ClientAppBalanceEntrySchemaSchema>;

export const ClientAppBalanceResponseSchema = z
  .object({
    balance: MoneySchema,
    unpaidSessions: z.int32(),
    entries: z.array(ClientAppBalanceEntrySchemaSchema).readonly(),
  })
  .readonly();
export type ClientAppBalanceResponse = z.output<typeof ClientAppBalanceResponseSchema>;

export const ClientAppDocumentResponseSchema = z
  .object({
    markdown: z.string(),
  })
  .readonly();
export type ClientAppDocumentResponse = z.output<typeof ClientAppDocumentResponseSchema>;

export const ClientAppHomeResponseSchema = z
  .object({
    clientName: z.string(),
    orgName: z.string(),
  })
  .readonly();
export type ClientAppHomeResponse = z.output<typeof ClientAppHomeResponseSchema>;

export const ClientAppInvitationRequestSchema = z
  .object({
    orgId: OrgIdSchema,
  })
  .readonly();
export type ClientAppInvitationRequest = z.output<typeof ClientAppInvitationRequestSchema>;

export const InstantSchema = z.iso.datetime({ offset: true }).brand<"Instant">();
export type Instant = z.output<typeof InstantSchema>;

export const ClientAppInvitationSchemaSchema = z
  .object({
    orgId: OrgIdSchema,
    orgName: z.string(),
    invitedAt: InstantSchema,
    clientCount: z.int32(),
  })
  .readonly();
export type ClientAppInvitationSchema = z.output<typeof ClientAppInvitationSchemaSchema>;

export const ClientAppInvitationsResponseSchema = z
  .object({
    invitations: z.array(ClientAppInvitationSchemaSchema).readonly(),
  })
  .readonly();
export type ClientAppInvitationsResponse = z.output<typeof ClientAppInvitationsResponseSchema>;

export const ClientAppLoginRequestSchema = z
  .object({
    phone: z.string(),
    code: z.string().nullable().optional(),
    acceptedTermsVersion: z.string().nullable().optional(),
  })
  .readonly();
export type ClientAppLoginRequest = z.output<typeof ClientAppLoginRequestSchema>;

export const MedicalCertificateStateSchemaExpiredSchema = z
  .object({
    type: z.literal("expired"),
    until: LocalDateSchema,
  })
  .readonly();
export type MedicalCertificateStateSchemaExpired = z.output<typeof MedicalCertificateStateSchemaExpiredSchema>;

export const MedicalCertificateStateSchemaMissingSchema = z
  .object({
    type: z.literal("missing"),
  })
  .readonly();
export type MedicalCertificateStateSchemaMissing = z.output<typeof MedicalCertificateStateSchemaMissingSchema>;

export const MedicalCertificateStateSchemaValidSchema = z
  .object({
    type: z.literal("valid"),
    until: LocalDateSchema,
    expiringSoon: z.boolean(),
  })
  .readonly();
export type MedicalCertificateStateSchemaValid = z.output<typeof MedicalCertificateStateSchemaValidSchema>;

export const MedicalCertificateStateSchemaSchema = z.discriminatedUnion("type", [MedicalCertificateStateSchemaExpiredSchema, MedicalCertificateStateSchemaMissingSchema, MedicalCertificateStateSchemaValidSchema]);
export type MedicalCertificateStateSchema = z.output<typeof MedicalCertificateStateSchemaSchema>;

export const UploadIdSchema = z.uuid().brand<"UploadId">();
export type UploadId = z.output<typeof UploadIdSchema>;

export const UploadResponseSchema = z
  .object({
    id: UploadIdSchema,
    url: z.string(),
    originalName: z.string(),
    contentType: z.string(),
    sizeBytes: z.int(),
  })
  .readonly();
export type UploadResponse = z.output<typeof UploadResponseSchema>;

export const MedicalCertificateSchemaSchema = z
  .object({
    state: MedicalCertificateStateSchemaSchema,
    document: UploadResponseSchema.nullable(),
    pendingDocument: UploadResponseSchema.nullable(),
  })
  .readonly();
export type MedicalCertificateSchema = z.output<typeof MedicalCertificateSchemaSchema>;

export const ClientAppMedicalCertificateResponseSchema = z
  .object({
    certificate: MedicalCertificateSchemaSchema.nullable(),
  })
  .readonly();
export type ClientAppMedicalCertificateResponse = z.output<typeof ClientAppMedicalCertificateResponseSchema>;

export const ClientAppMembershipDebitSchemaSchema = z
  .object({
    sessionId: SessionIdSchema,
    sessionDate: LocalDateSchema,
    groupName: z.string().nullable(),
  })
  .readonly();
export type ClientAppMembershipDebitSchema = z.output<typeof ClientAppMembershipDebitSchemaSchema>;

export const ClientAppMembershipFreezeSchemaSchema = z
  .object({
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
  })
  .readonly();
export type ClientAppMembershipFreezeSchema = z.output<typeof ClientAppMembershipFreezeSchemaSchema>;

export const ClientAppMembershipStateSchema = z.enum(["INACTIVE", "ACTIVE", "CLOSED", "REVOKED"]);
export type ClientAppMembershipState = z.output<typeof ClientAppMembershipStateSchema>;

export const MembershipIdSchema = z.uuid().brand<"MembershipId">();
export type MembershipId = z.output<typeof MembershipIdSchema>;

export const EndingSoonReasonSchema = z.enum(["BY_DATE", "BY_SESSIONS"]);
export type EndingSoonReason = z.output<typeof EndingSoonReasonSchema>;

export const ClientAppMembershipSchemaSchema = z
  .object({
    id: MembershipIdSchema,
    name: z.string(),
    state: ClientAppMembershipStateSchema,
    sessionsTotal: z.int32().nullable(),
    sessionsRemaining: z.int32().nullable(),
    startDate: LocalDateSchema.nullable(),
    endDate: LocalDateSchema.nullable(),
    activateOn: LocalDateSchema.nullable(),
    endingSoon: z.array(EndingSoonReasonSchema).readonly(),
    ended: z.boolean(),
    freeze: ClientAppMembershipFreezeSchemaSchema.nullable(),
    closedOn: LocalDateSchema.nullable(),
    debits: z.array(ClientAppMembershipDebitSchemaSchema).readonly(),
  })
  .readonly();
export type ClientAppMembershipSchema = z.output<typeof ClientAppMembershipSchemaSchema>;

export const ClientAppMembershipsResponseSchema = z
  .object({
    memberships: z.array(ClientAppMembershipSchemaSchema).readonly(),
  })
  .readonly();
export type ClientAppMembershipsResponse = z.output<typeof ClientAppMembershipsResponseSchema>;

export const LocalTimeSchema = z.iso.time().brand<"LocalTime">();
export type LocalTime = z.output<typeof LocalTimeSchema>;

export const ClientAppMovedFromSchemaSchema = z
  .object({
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
  })
  .readonly();
export type ClientAppMovedFromSchema = z.output<typeof ClientAppMovedFromSchemaSchema>;

export const ClientAppProfileRequestSchema = z
  .object({
    orgId: OrgIdSchema,
    clientId: ClientIdSchema,
  })
  .readonly();
export type ClientAppProfileRequest = z.output<typeof ClientAppProfileRequestSchema>;

export const ClientAppProfileSchemaSchema = z
  .object({
    orgId: OrgIdSchema,
    orgName: z.string(),
    clientId: ClientIdSchema,
    clientName: z.string(),
  })
  .readonly();
export type ClientAppProfileSchema = z.output<typeof ClientAppProfileSchemaSchema>;

export const ClientAppProfilesResponseSchema = z
  .object({
    profiles: z.array(ClientAppProfileSchemaSchema).readonly(),
    newInvitations: z.int32(),
  })
  .readonly();
export type ClientAppProfilesResponse = z.output<typeof ClientAppProfilesResponseSchema>;

export const ClientAppRefreshRequestSchema = z
  .object({
    refreshToken: z.string(),
  })
  .readonly();
export type ClientAppRefreshRequest = z.output<typeof ClientAppRefreshRequestSchema>;

export const ClientAppRequestCallRequestSchema = z
  .object({
    phone: z.string(),
  })
  .readonly();
export type ClientAppRequestCallRequest = z.output<typeof ClientAppRequestCallRequestSchema>;

export const ClientAppRequestCallResponseSchema = z
  .object({
    started: z.boolean(),
    retryAfterSeconds: z.int(),
    callPhone: z.string().nullable(),
    callPhoneHtml: z.string().nullable(),
    expiresInSeconds: z.int(),
    termsVersion: z.string(),
  })
  .readonly();
export type ClientAppRequestCallResponse = z.output<typeof ClientAppRequestCallResponseSchema>;

export const ClientAppRequestCodeRequestSchema = z
  .object({
    phone: z.string(),
  })
  .readonly();
export type ClientAppRequestCodeRequest = z.output<typeof ClientAppRequestCodeRequestSchema>;

export const ClientAppRequestCodeResponseSchema = z
  .object({
    sent: z.boolean(),
    retryAfterSeconds: z.int(),
    termsVersion: z.string(),
  })
  .readonly();
export type ClientAppRequestCodeResponse = z.output<typeof ClientAppRequestCodeResponseSchema>;

export const ClientAppScheduleRequestSchema = z
  .object({
    orgId: OrgIdSchema,
    clientId: ClientIdSchema,
    weekOf: LocalDateSchema.nullable().optional(),
  })
  .readonly();
export type ClientAppScheduleRequest = z.output<typeof ClientAppScheduleRequestSchema>;

export const SessionStatusSchema = z.enum(["SCHEDULED", "COMPLETED", "CANCELLED"]);
export type SessionStatus = z.output<typeof SessionStatusSchema>;

export const ClientAppScheduleSessionSchemaSchema = z
  .object({
    sessionId: SessionIdSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    groupName: z.string().nullable(),
    hallName: z.string(),
    coaches: z.array(z.string()).readonly(),
    status: SessionStatusSchema,
    movedFrom: ClientAppMovedFromSchemaSchema.nullable(),
    hasStarted: z.boolean(),
    absenceNoticeAt: InstantSchema.nullable(),
  })
  .readonly();
export type ClientAppScheduleSessionSchema = z.output<typeof ClientAppScheduleSessionSchemaSchema>;

export const ClientAppScheduleResponseSchema = z
  .object({
    weekStart: LocalDateSchema,
    today: LocalDateSchema,
    sessions: z.array(ClientAppScheduleSessionSchemaSchema).readonly(),
    next: ClientAppScheduleSessionSchemaSchema.nullable(),
  })
  .readonly();
export type ClientAppScheduleResponse = z.output<typeof ClientAppScheduleResponseSchema>;

export const ClientAppSessionIdSchema = z.uuid().brand<"ClientAppSessionId">();
export type ClientAppSessionId = z.output<typeof ClientAppSessionIdSchema>;

export const DevicePlatformSchema = z.enum(["MACOS", "WINDOWS", "LINUX", "IOS", "ANDROID", "OTHER"]);
export type DevicePlatform = z.output<typeof DevicePlatformSchema>;

export const ClientAppSessionSchemaSchema = z
  .object({
    id: ClientAppSessionIdSchema,
    browser: z.string().nullable(),
    os: z.string().nullable(),
    platform: DevicePlatformSchema,
    ip: z.string().nullable(),
    createdAt: InstantSchema,
    lastSeenAt: InstantSchema,
    current: z.boolean(),
  })
  .readonly();
export type ClientAppSessionSchema = z.output<typeof ClientAppSessionSchemaSchema>;

export const ClientAppSessionsResponseSchema = z
  .object({
    sessions: z.array(ClientAppSessionSchemaSchema).readonly(),
    phone: z.string(),
  })
  .readonly();
export type ClientAppSessionsResponse = z.output<typeof ClientAppSessionsResponseSchema>;

export const ClientAppTerminateSessionRequestSchema = z
  .object({
    sessionId: ClientAppSessionIdSchema,
  })
  .readonly();
export type ClientAppTerminateSessionRequest = z.output<typeof ClientAppTerminateSessionRequestSchema>;

export const ClientAppTokensResponseSchema = z
  .object({
    accessToken: z.string(),
    refreshToken: z.string(),
  })
  .readonly();
export type ClientAppTokensResponse = z.output<typeof ClientAppTokensResponseSchema>;

export const ClientAppVisitSchemaSchema = z
  .object({
    sessionId: SessionIdSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    groupName: z.string().nullable(),
    presence: AttendancePresenceSchema,
  })
  .readonly();
export type ClientAppVisitSchema = z.output<typeof ClientAppVisitSchemaSchema>;

export const ClientAppVisitsRequestSchema = z
  .object({
    orgId: OrgIdSchema,
    clientId: ClientIdSchema,
    monthOf: LocalDateSchema.nullable().optional(),
  })
  .readonly();
export type ClientAppVisitsRequest = z.output<typeof ClientAppVisitsRequestSchema>;

export const ClientAppVisitsResponseSchema = z
  .object({
    monthStart: LocalDateSchema,
    visits: z.array(ClientAppVisitSchemaSchema).readonly(),
    presentCount: z.int32(),
    planned: z.array(LocalDateSchema).readonly(),
    today: LocalDateSchema,
  })
  .readonly();
export type ClientAppVisitsResponse = z.output<typeof ClientAppVisitsResponseSchema>;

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

/** Все эндпоинты API: путь без `/api/` → метод, формат запроса и ответа. */
export const endpoints = {
  "client-app/absence-notices/cancel": {
    method: "POST",
    in: "body",
    request: ClientAppAbsenceNoticeRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app/absence-notices/create": {
    method: "POST",
    in: "body",
    request: ClientAppAbsenceNoticeRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app/account/delete": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "client-app/auth/login": {
    method: "POST",
    in: "body",
    request: ClientAppLoginRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app/auth/logout": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "client-app/auth/mobile/login": {
    method: "POST",
    in: "body",
    request: ClientAppLoginRequestSchema,
    out: "json",
    response: ClientAppTokensResponseSchema,
  },
  "client-app/auth/mobile/refresh": {
    method: "POST",
    in: "body",
    request: ClientAppRefreshRequestSchema,
    out: "json",
    response: ClientAppTokensResponseSchema,
  },
  "client-app/auth/refresh": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "client-app/auth/request-call": {
    method: "POST",
    in: "body",
    request: ClientAppRequestCallRequestSchema,
    out: "json",
    response: ClientAppRequestCallResponseSchema,
  },
  "client-app/auth/request-code": {
    method: "POST",
    in: "body",
    request: ClientAppRequestCodeRequestSchema,
    out: "json",
    response: ClientAppRequestCodeResponseSchema,
  },
  "client-app/balance": {
    method: "GET",
    in: "query",
    request: ClientAppProfileRequestSchema,
    out: "json",
    response: ClientAppBalanceResponseSchema,
  },
  "client-app/connect": {
    method: "POST",
    in: "body",
    request: ClientAppInvitationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app/home": {
    method: "GET",
    in: "query",
    request: ClientAppProfileRequestSchema,
    out: "json",
    response: ClientAppHomeResponseSchema,
  },
  "client-app/invitations": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ClientAppInvitationsResponseSchema,
  },
  "client-app/medical-certificate": {
    method: "GET",
    in: "query",
    request: ClientAppProfileRequestSchema,
    out: "json",
    response: ClientAppMedicalCertificateResponseSchema,
  },
  "client-app/medical-certificate/upload": {
    method: "POST",
    in: "multipart",
    request: z.instanceof(FormData),
    out: "empty",
    response: z.undefined(),
  },
  "client-app/memberships": {
    method: "GET",
    in: "query",
    request: ClientAppProfileRequestSchema,
    out: "json",
    response: ClientAppMembershipsResponseSchema,
  },
  "client-app/not-me": {
    method: "POST",
    in: "body",
    request: ClientAppInvitationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app/privacy-policy": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ClientAppDocumentResponseSchema,
  },
  "client-app/profiles": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ClientAppProfilesResponseSchema,
  },
  "client-app/schedule": {
    method: "GET",
    in: "query",
    request: ClientAppScheduleRequestSchema,
    out: "json",
    response: ClientAppScheduleResponseSchema,
  },
  "client-app/sessions": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ClientAppSessionsResponseSchema,
  },
  "client-app/sessions/terminate": {
    method: "POST",
    in: "body",
    request: ClientAppTerminateSessionRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app/sessions/terminate-others": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "client-app/visits": {
    method: "GET",
    in: "query",
    request: ClientAppVisitsRequestSchema,
    out: "json",
    response: ClientAppVisitsResponseSchema,
  },
} as const;
