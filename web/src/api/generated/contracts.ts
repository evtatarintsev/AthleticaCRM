// Сгенерировано задачей :server:generateWebContracts из маршрутов сервера и схем shared.
// Не редактировать вручную: после изменения схем выполните `npm run contracts`.

import { z } from "zod";

export const ActivationModeSchema = z.enum(["IMMEDIATE", "ON_DATE", "ON_FIRST_VISIT"]);
export type ActivationMode = z.output<typeof ActivationModeSchema>;

export const ActivationReasonSchema = z.enum(["ON_ISSUE", "ON_DATE", "ON_DEADLINE", "FIRST_VISIT"]);
export type ActivationReason = z.output<typeof ActivationReasonSchema>;

export const ClientIdSchema = z.uuid().brand<"ClientId">();
export type ClientId = z.output<typeof ClientIdSchema>;

export const AddClientNoteRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    text: z.string().max(2000),
  })
  .readonly();
export type AddClientNoteRequest = z.output<typeof AddClientNoteRequestSchema>;

export const GroupIdSchema = z.uuid().brand<"GroupId">();
export type GroupId = z.output<typeof GroupIdSchema>;

export const AddClientToGroupsRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    groupIds: z.array(GroupIdSchema).readonly(),
  })
  .readonly();
export type AddClientToGroupsRequest = z.output<typeof AddClientToGroupsRequestSchema>;

export const AddClientsToGroupRequestSchema = z
  .object({
    clientIds: z.array(ClientIdSchema).readonly(),
    groupId: GroupIdSchema,
  })
  .readonly();
export type AddClientsToGroupRequest = z.output<typeof AddClientsToGroupRequestSchema>;

export const CurrencySchema = z.enum(["RUB", "USD", "EUR", "KZT", "BYN", "UAH"]);
export type Currency = z.output<typeof CurrencySchema>;

export const MoneySchema = z
  .object({
    minorUnits: z.int(),
    currency: CurrencySchema,
  })
  .readonly();
export type Money = z.output<typeof MoneySchema>;

export const AdjustAdvanceRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    amount: MoneySchema,
    comment: z.string(),
  })
  .readonly();
export type AdjustAdvanceRequest = z.output<typeof AdjustAdvanceRequestSchema>;

export const CashAccountIdSchema = z.uuid().brand<"CashAccountId">();
export type CashAccountId = z.output<typeof CashAccountIdSchema>;

export const ArchiveCashAccountRequestSchema = z
  .object({
    id: CashAccountIdSchema,
    archived: z.boolean(),
  })
  .readonly();
export type ArchiveCashAccountRequest = z.output<typeof ArchiveCashAccountRequestSchema>;

export const CashArticleIdSchema = z.uuid().brand<"CashArticleId">();
export type CashArticleId = z.output<typeof CashArticleIdSchema>;

export const ArchiveCashArticleRequestSchema = z
  .object({
    id: CashArticleIdSchema,
    archived: z.boolean(),
  })
  .readonly();
export type ArchiveCashArticleRequest = z.output<typeof ArchiveCashArticleRequestSchema>;

export const ArchiveClientRequestSchema = z
  .object({
    clientIds: z.array(ClientIdSchema).readonly(),
  })
  .readonly();
export type ArchiveClientRequest = z.output<typeof ArchiveClientRequestSchema>;

export const TariffPlanIdSchema = z.uuid().brand<"TariffPlanId">();
export type TariffPlanId = z.output<typeof TariffPlanIdSchema>;

export const ArchiveTariffPlanRequestSchema = z
  .object({
    id: TariffPlanIdSchema,
    archived: z.boolean(),
  })
  .readonly();
export type ArchiveTariffPlanRequest = z.output<typeof ArchiveTariffPlanRequestSchema>;

export const ChannelIntegrationIdSchema = z.uuid().brand<"ChannelIntegrationId">();
export type ChannelIntegrationId = z.output<typeof ChannelIntegrationIdSchema>;

export const AssignChatRequestSchema = z
  .object({
    integrationId: ChannelIntegrationIdSchema,
    address: z.string(),
    clientId: ClientIdSchema,
  })
  .readonly();
export type AssignChatRequest = z.output<typeof AssignChatRequestSchema>;

export const EmployeeIdSchema = z.uuid().brand<"EmployeeId">();
export type EmployeeId = z.output<typeof EmployeeIdSchema>;

export const TaskIdSchema = z.uuid().brand<"TaskId">();
export type TaskId = z.output<typeof TaskIdSchema>;

export const AssignTaskRequestSchema = z
  .object({
    taskIds: z.array(TaskIdSchema).readonly(),
    assigneeId: EmployeeIdSchema,
  })
  .readonly();
export type AssignTaskRequest = z.output<typeof AssignTaskRequestSchema>;

export const AssistantBlockClientCreatedSchema = z
  .object({
    type: z.literal("client_created"),
    clientId: ClientIdSchema,
  })
  .readonly();
export type AssistantBlockClientCreated = z.output<typeof AssistantBlockClientCreatedSchema>;

export const LocalDateSchema = z.iso.date().brand<"LocalDate">();
export type LocalDate = z.output<typeof LocalDateSchema>;

export const ContactTypeSchema = z.enum(["PHONE", "EMAIL", "TELEGRAM", "VK", "FACEBOOK"]);
export type ContactType = z.output<typeof ContactTypeSchema>;

export const ClientContactInputSchema = z
  .object({
    type: ContactTypeSchema,
    value: z.string(),
    label: z.string().nullable(),
    isPrimary: z.boolean(),
  })
  .readonly();
export type ClientContactInput = z.output<typeof ClientContactInputSchema>;

export const GenderSchema = z.enum(["MALE", "FEMALE"]);
export type Gender = z.output<typeof GenderSchema>;

export const CustomFieldKeySchema = z.string().regex(/^[a-z_]+$/).brand<"CustomFieldKey">();
export type CustomFieldKey = z.output<typeof CustomFieldKeySchema>;

export const CustomFieldValueBoolSchema = z
  .object({
    type: z.literal("bool"),
    fieldKey: CustomFieldKeySchema,
    value: z.boolean(),
  })
  .readonly();
export type CustomFieldValueBool = z.output<typeof CustomFieldValueBoolSchema>;

export const CustomFieldValueDateSchema = z
  .object({
    type: z.literal("date"),
    fieldKey: CustomFieldKeySchema,
    value: LocalDateSchema,
  })
  .readonly();
export type CustomFieldValueDate = z.output<typeof CustomFieldValueDateSchema>;

export const CustomFieldValueNumberSchema = z
  .object({
    type: z.literal("number"),
    fieldKey: CustomFieldKeySchema,
    value: z.number(),
  })
  .readonly();
export type CustomFieldValueNumber = z.output<typeof CustomFieldValueNumberSchema>;

export const CustomFieldValueSelectSchema = z
  .object({
    type: z.literal("select"),
    fieldKey: CustomFieldKeySchema,
    value: z.string(),
  })
  .readonly();
export type CustomFieldValueSelect = z.output<typeof CustomFieldValueSelectSchema>;

export const CustomFieldValueTextSchema = z
  .object({
    type: z.literal("text"),
    fieldKey: CustomFieldKeySchema,
    value: z.string(),
  })
  .readonly();
export type CustomFieldValueText = z.output<typeof CustomFieldValueTextSchema>;

export const CustomFieldValueSchema = z.discriminatedUnion("type", [CustomFieldValueBoolSchema, CustomFieldValueDateSchema, CustomFieldValueNumberSchema, CustomFieldValueSelectSchema, CustomFieldValueTextSchema]);
export type CustomFieldValue = z.output<typeof CustomFieldValueSchema>;

export const AssistantClientPayloadSchema = z
  .object({
    name: z.string(),
    gender: GenderSchema,
    birthday: LocalDateSchema.nullable(),
    contacts: z.array(ClientContactInputSchema).readonly(),
    customFields: z.array(CustomFieldValueSchema).readonly(),
    customFieldLabels: z.record(z.string(), z.string()).readonly(),
  })
  .readonly();
export type AssistantClientPayload = z.output<typeof AssistantClientPayloadSchema>;

export const AssistantDraftStatusSchema = z.enum(["pending", "executed", "superseded"]);
export type AssistantDraftStatus = z.output<typeof AssistantDraftStatusSchema>;

export const AssistantBlockClientDraftSchema = z
  .object({
    type: z.literal("client_draft"),
    clientId: ClientIdSchema,
    payload: AssistantClientPayloadSchema,
    status: AssistantDraftStatusSchema,
  })
  .readonly();
export type AssistantBlockClientDraft = z.output<typeof AssistantBlockClientDraftSchema>;

export const AssistantBlockImportCompletedSchema = z
  .object({
    type: z.literal("import_completed"),
    draftId: z.uuid(),
    created: z.int32(),
  })
  .readonly();
export type AssistantBlockImportCompleted = z.output<typeof AssistantBlockImportCompletedSchema>;

export const AssistantImportCountsSchema = z
  .object({
    total: z.int32(),
    ready: z.int32(),
    exists: z.int32(),
    duplicateInFile: z.int32(),
    possibleDuplicate: z.int32(),
    error: z.int32(),
    warnings: z.int32(),
  })
  .readonly();
export type AssistantImportCounts = z.output<typeof AssistantImportCountsSchema>;

export const AssistantImportRowErrorSchema = z.enum(["name_required", "gender_required", "invalid_date", "invalid_contact", "invalid_field", "field_required"]);
export type AssistantImportRowError = z.output<typeof AssistantImportRowErrorSchema>;

export const AssistantImportRowStatusSchema = z.enum(["ready", "exists", "duplicate_in_file", "possible_duplicate", "error"]);
export type AssistantImportRowStatus = z.output<typeof AssistantImportRowStatusSchema>;

export const AssistantImportWarningSchema = z.enum(["uncertain", "contact_dropped", "possible_duplicate"]);
export type AssistantImportWarning = z.output<typeof AssistantImportWarningSchema>;

export const AssistantImportRowSchema = z
  .object({
    row: z.int32(),
    sheet: z.string().nullable(),
    photo: z.int32().nullable(),
    line: z.int32(),
    status: AssistantImportRowStatusSchema,
    name: z.string().nullable(),
    client: AssistantClientPayloadSchema.nullable(),
    error: AssistantImportRowErrorSchema.nullable(),
    errorField: z.string().nullable(),
    warnings: z.array(AssistantImportWarningSchema).readonly(),
    uncertainFields: z.array(z.string()).readonly(),
    existingClientId: ClientIdSchema.nullable(),
  })
  .readonly();
export type AssistantImportRow = z.output<typeof AssistantImportRowSchema>;

export const AssistantBlockImportDraftSchema = z
  .object({
    type: z.literal("import_draft"),
    draftId: z.uuid(),
    status: AssistantDraftStatusSchema,
    counts: AssistantImportCountsSchema,
    problems: z.array(AssistantImportRowSchema).readonly(),
    preview: z.array(AssistantImportRowSchema).readonly(),
    customFieldLabels: z.record(z.string(), z.string()).readonly(),
  })
  .readonly();
export type AssistantBlockImportDraft = z.output<typeof AssistantBlockImportDraftSchema>;

export const AssistantBlockSchema = z.discriminatedUnion("type", [AssistantBlockClientCreatedSchema, AssistantBlockClientDraftSchema, AssistantBlockImportCompletedSchema, AssistantBlockImportDraftSchema]);
export type AssistantBlock = z.output<typeof AssistantBlockSchema>;

export const AssistantConfirmRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type AssistantConfirmRequest = z.output<typeof AssistantConfirmRequestSchema>;

export const AssistantConfirmResponseSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type AssistantConfirmResponse = z.output<typeof AssistantConfirmResponseSchema>;

export const AssistantMessageRoleSchema = z.enum(["user", "assistant"]);
export type AssistantMessageRole = z.output<typeof AssistantMessageRoleSchema>;

export const AssistantMessageStatusSchema = z.enum(["processing", "completed", "failed"]);
export type AssistantMessageStatus = z.output<typeof AssistantMessageStatusSchema>;

export const AssistantMessageSchema = z
  .object({
    id: z.uuid(),
    role: AssistantMessageRoleSchema,
    text: z.string(),
    status: AssistantMessageStatusSchema,
    blocks: z.array(AssistantBlockSchema).readonly(),
    errorCode: z.string().nullable(),
    attachments: z.array(z.string()).readonly(),
  })
  .readonly();
export type AssistantMessage = z.output<typeof AssistantMessageSchema>;

export const AssistantDialogResponseSchema = z
  .object({
    id: z.uuid(),
    messages: z.array(AssistantMessageSchema).readonly(),
  })
  .readonly();
export type AssistantDialogResponse = z.output<typeof AssistantDialogResponseSchema>;

export const AssistantImportConfirmRequestSchema = z
  .object({
    draftId: z.uuid(),
  })
  .readonly();
export type AssistantImportConfirmRequest = z.output<typeof AssistantImportConfirmRequestSchema>;

export const AssistantImportConfirmResponseSchema = z
  .object({
    created: z.int32(),
  })
  .readonly();
export type AssistantImportConfirmResponse = z.output<typeof AssistantImportConfirmResponseSchema>;

export const UploadIdSchema = z.uuid().brand<"UploadId">();
export type UploadId = z.output<typeof UploadIdSchema>;

export const AssistantSendRequestSchema = z
  .object({
    dialogId: z.uuid(),
    text: z.string(),
    attachments: z.array(UploadIdSchema).readonly().optional(),
  })
  .readonly();
export type AssistantSendRequest = z.output<typeof AssistantSendRequestSchema>;

export const AssistantSettingsRequestSchema = z
  .object({
    enabled: z.boolean(),
    dailyMessageLimit: z.int32(),
  })
  .readonly();
export type AssistantSettingsRequest = z.output<typeof AssistantSettingsRequestSchema>;

export const AssistantSettingsResponseSchema = z
  .object({
    available: z.boolean(),
    enabled: z.boolean(),
    dailyMessageLimit: z.int32(),
    acceptedMessages: z.int32(),
  })
  .readonly();
export type AssistantSettingsResponse = z.output<typeof AssistantSettingsResponseSchema>;

export const AssistantStatusResponseSchema = z
  .object({
    available: z.boolean(),
    enabled: z.boolean(),
    permitted: z.boolean(),
  })
  .readonly();
export type AssistantStatusResponse = z.output<typeof AssistantStatusResponseSchema>;

export const ClientDocIdSchema = z.uuid().brand<"ClientDocId">();
export type ClientDocId = z.output<typeof ClientDocIdSchema>;

export const AttachClientDocRequestSchema = z
  .object({
    docId: ClientDocIdSchema,
    clientId: ClientIdSchema,
    uploadId: UploadIdSchema,
    name: z.string(),
  })
  .readonly();
export type AttachClientDocRequest = z.output<typeof AttachClientDocRequestSchema>;

export const AttachTaskUploadRequestSchema = z
  .object({
    taskId: TaskIdSchema,
    uploadId: UploadIdSchema,
  })
  .readonly();
export type AttachTaskUploadRequest = z.output<typeof AttachTaskUploadRequestSchema>;

export const AttendanceControlSettingsResponseSchema = z
  .object({
    overdueTaskEnabled: z.boolean(),
    overdueTaskDelayMinutes: z.int32(),
  })
  .readonly();
export type AttendanceControlSettingsResponse = z.output<typeof AttendanceControlSettingsResponseSchema>;

export const AttendanceLabelIdSchema = z.uuid().brand<"AttendanceLabelId">();
export type AttendanceLabelId = z.output<typeof AttendanceLabelIdSchema>;

export const AttendanceLabelListRequestSchema = z
  .object({
    includeArchived: z.boolean().optional(),
  })
  .readonly();
export type AttendanceLabelListRequest = z.output<typeof AttendanceLabelListRequestSchema>;

export const AttendanceLabelScopeSchema = z.enum(["PRESENT", "ABSENT", "ANY"]);
export type AttendanceLabelScope = z.output<typeof AttendanceLabelScopeSchema>;

export const AttendanceLabelSchemaSchema = z
  .object({
    id: AttendanceLabelIdSchema,
    name: z.string(),
    scope: AttendanceLabelScopeSchema,
    position: z.int32(),
    isArchived: z.boolean(),
  })
  .readonly();
export type AttendanceLabelSchema = z.output<typeof AttendanceLabelSchemaSchema>;

export const AttendanceLabelListResponseSchema = z
  .object({
    labels: z.array(AttendanceLabelSchemaSchema).readonly(),
  })
  .readonly();
export type AttendanceLabelListResponse = z.output<typeof AttendanceLabelListResponseSchema>;

export const AttendanceLabelRequestSchema = z
  .object({
    id: AttendanceLabelIdSchema,
  })
  .readonly();
export type AttendanceLabelRequest = z.output<typeof AttendanceLabelRequestSchema>;

export const AttendancePresenceSchema = z.enum(["PRESENT", "ABSENT"]);
export type AttendancePresence = z.output<typeof AttendancePresenceSchema>;

export const SessionIdSchema = z.uuid().brand<"SessionId">();
export type SessionId = z.output<typeof SessionIdSchema>;

export const AttendanceMarkSchemaSchema = z
  .object({
    sessionId: SessionIdSchema,
    presence: AttendancePresenceSchema,
    labels: z.array(AttendanceLabelSchemaSchema).readonly(),
  })
  .readonly();
export type AttendanceMarkSchema = z.output<typeof AttendanceMarkSchemaSchema>;

export const LocalTimeSchema = z.iso.time().brand<"LocalTime">();
export type LocalTime = z.output<typeof LocalTimeSchema>;

export const AttendanceSessionSchemaSchema = z
  .object({
    id: SessionIdSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
  })
  .readonly();
export type AttendanceSessionSchema = z.output<typeof AttendanceSessionSchemaSchema>;

export const AuditLogSubjectSchema = z
  .object({
    type: z.string(),
    id: z.uuid(),
    title: z.string(),
    isAvailable: z.boolean(),
    targetId: z.uuid().nullable(),
  })
  .readonly();
export type AuditLogSubject = z.output<typeof AuditLogSubjectSchema>;

export const AuditLogItemSchema = z
  .object({
    id: z.uuid(),
    userId: z.uuid().nullable(),
    username: z.string(),
    actionType: z.string(),
    description: z.string(),
    entityType: z.string().nullable(),
    entityId: z.uuid().nullable(),
    subject: AuditLogSubjectSchema.nullable(),
    data: z.string().nullable(),
    ipAddress: z.string().nullable(),
    createdAt: z.string(),
  })
  .readonly();
export type AuditLogItem = z.output<typeof AuditLogItemSchema>;

export const UserIdSchema = z.uuid().brand<"UserId">();
export type UserId = z.output<typeof UserIdSchema>;

export const AuditLogListRequestSchema = z
  .object({
    page: z.int32().optional(),
    pageSize: z.int32().optional(),
    actionType: z.string().nullable().optional(),
    userId: UserIdSchema.nullable().optional(),
    entityType: z.string().nullable().optional(),
    from: z.string().nullable().optional(),
    to: z.string().nullable().optional(),
  })
  .readonly();
export type AuditLogListRequest = z.output<typeof AuditLogListRequestSchema>;

export const AuditLogListResponseSchema = z
  .object({
    items: z.array(AuditLogItemSchema).readonly(),
    total: z.int(),
    page: z.int32(),
    pageSize: z.int32(),
  })
  .readonly();
export type AuditLogListResponse = z.output<typeof AuditLogListResponseSchema>;

export const AuditLogUserSchema = z
  .object({
    id: UserIdSchema,
    username: z.string(),
  })
  .readonly();
export type AuditLogUser = z.output<typeof AuditLogUserSchema>;

export const AuditLogUsersResponseSchema = z
  .object({
    items: z.array(AuditLogUserSchema).readonly(),
  })
  .readonly();
export type AuditLogUsersResponse = z.output<typeof AuditLogUsersResponseSchema>;

export const AuthBranchesRequestSchema = z
  .object({
    username: z.string(),
    password: z.string(),
  })
  .readonly();
export type AuthBranchesRequest = z.output<typeof AuthBranchesRequestSchema>;

export const BranchIdSchema = z.uuid().brand<"BranchId">();
export type BranchId = z.output<typeof BranchIdSchema>;

export const BranchDetailResponseSchema = z
  .object({
    id: BranchIdSchema,
    name: z.string(),
  })
  .readonly();
export type BranchDetailResponse = z.output<typeof BranchDetailResponseSchema>;

export const AuthBranchesResponseSchema = z
  .object({
    branches: z.array(BranchDetailResponseSchema).readonly(),
  })
  .readonly();
export type AuthBranchesResponse = z.output<typeof AuthBranchesResponseSchema>;

export const OrgInfoSchema = z
  .object({
    name: z.string(),
    balance: MoneySchema.nullable(),
    timezone: z.string(),
  })
  .readonly();
export type OrgInfo = z.output<typeof OrgInfoSchema>;

export const UserPermissionSchema = z.enum(["CAN_MANAGE_ORG_BALANCE", "CAN_VIEW_CLIENT_BALANCE", "CAN_ACCEPT_PAYMENTS", "CAN_MANAGE_FINANCE", "CAN_VIEW_FINANCE", "CAN_VIEW_REPORTS", "CAN_VIEW_ALL_TASKS", "CAN_MANAGE_TASKS", "CAN_USE_ASSISTANT", "CAN_MANAGE_WIDGETS", "CAN_MANAGE_TELEGRAM_GATEWAY", "CAN_MANAGE_CLIENT_APP"]);
export type UserPermission = z.output<typeof UserPermissionSchema>;

export const AuthMeResponseSchema = z
  .object({
    id: UserIdSchema,
    employeeId: EmployeeIdSchema,
    username: z.string(),
    name: z.string(),
    avatarId: UploadIdSchema.nullable(),
    orgInfo: OrgInfoSchema,
    currentBranch: BranchDetailResponseSchema,
    permissions: z.array(UserPermissionSchema).readonly(),
    emailVerificationPending: z.boolean(),
    demo: z.boolean(),
  })
  .readonly();
export type AuthMeResponse = z.output<typeof AuthMeResponseSchema>;

export const AuthSessionIdSchema = z.uuid().brand<"AuthSessionId">();
export type AuthSessionId = z.output<typeof AuthSessionIdSchema>;

export const BirthdayWindowSchema = z.enum(["TODAY", "TOMORROW", "WEEK"]);
export type BirthdayWindow = z.output<typeof BirthdayWindowSchema>;

export const BlockEmployeeRequestSchema = z
  .object({
    employeeId: EmployeeIdSchema,
  })
  .readonly();
export type BlockEmployeeRequest = z.output<typeof BlockEmployeeRequestSchema>;

export const BranchCreateRequestSchema = z
  .object({
    id: BranchIdSchema,
    name: z.string().trim().min(1),
  })
  .readonly();
export type BranchCreateRequest = z.output<typeof BranchCreateRequestSchema>;

export const BranchListResponseSchema = z
  .object({
    branches: z.array(BranchDetailResponseSchema).readonly(),
  })
  .readonly();
export type BranchListResponse = z.output<typeof BranchListResponseSchema>;

export const BranchUpdateRequestSchema = z
  .object({
    id: BranchIdSchema,
    name: z.string().trim().min(1),
  })
  .readonly();
export type BranchUpdateRequest = z.output<typeof BranchUpdateRequestSchema>;

export const BulkUpdateTasksResponseSchema = z
  .object({
    updated: z.int32(),
  })
  .readonly();
export type BulkUpdateTasksResponse = z.output<typeof BulkUpdateTasksResponseSchema>;

export const SaleIdSchema = z.uuid().brand<"SaleId">();
export type SaleId = z.output<typeof SaleIdSchema>;

export const CancelSaleRequestSchema = z
  .object({
    saleId: SaleIdSchema,
    reason: z.string(),
  })
  .readonly();
export type CancelSaleRequest = z.output<typeof CancelSaleRequestSchema>;

export const CashAccountKindSchema = z.enum(["CASH", "BANK", "ACQUIRING", "ONLINE"]);
export type CashAccountKind = z.output<typeof CashAccountKindSchema>;

export const CashAccountSchemaSchema = z
  .object({
    id: CashAccountIdSchema,
    name: z.string(),
    kind: CashAccountKindSchema,
    branchId: BranchIdSchema.nullable(),
    archived: z.boolean(),
    balance: MoneySchema,
  })
  .readonly();
export type CashAccountSchema = z.output<typeof CashAccountSchemaSchema>;

export const CashAccountBalancesResponseSchema = z
  .object({
    accounts: z.array(CashAccountSchemaSchema).readonly(),
    total: MoneySchema,
  })
  .readonly();
export type CashAccountBalancesResponse = z.output<typeof CashAccountBalancesResponseSchema>;

export const CashDirectionSchema = z.enum(["INCOME", "EXPENSE"]);
export type CashDirection = z.output<typeof CashDirectionSchema>;

export const CashArticleSchemaSchema = z
  .object({
    id: CashArticleIdSchema,
    name: z.string(),
    direction: CashDirectionSchema,
    parentId: CashArticleIdSchema.nullable(),
    isGroup: z.boolean(),
    systemCode: z.string().nullable(),
    archived: z.boolean(),
  })
  .readonly();
export type CashArticleSchema = z.output<typeof CashArticleSchemaSchema>;

export const CashArticlesResponseSchema = z
  .object({
    articles: z.array(CashArticleSchemaSchema).readonly(),
  })
  .readonly();
export type CashArticlesResponse = z.output<typeof CashArticlesResponseSchema>;

export const CashFlowReportRequestSchema = z
  .object({
    from: LocalDateSchema,
    to: LocalDateSchema,
    cashAccountIds: z.array(CashAccountIdSchema).readonly().optional(),
  })
  .readonly();
export type CashFlowReportRequest = z.output<typeof CashFlowReportRequestSchema>;

export const CashFlowRowSchema = z
  .object({
    articleId: CashArticleIdSchema.nullable(),
    name: z.string(),
    parentId: CashArticleIdSchema.nullable(),
    parentName: z.string().nullable(),
    direction: CashDirectionSchema.nullable(),
    kind: z.string(),
    amounts: z.array(MoneySchema).readonly(),
    total: MoneySchema,
  })
  .readonly();
export type CashFlowRow = z.output<typeof CashFlowRowSchema>;

export const CashFlowReportResponseSchema = z
  .object({
    months: z.array(z.string()).readonly(),
    rows: z.array(CashFlowRowSchema).readonly(),
    opening: MoneySchema,
    closing: MoneySchema,
    receipts: MoneySchema,
    expenses: MoneySchema,
  })
  .readonly();
export type CashFlowReportResponse = z.output<typeof CashFlowReportResponseSchema>;

export const PerformedBySchema = z
  .object({
    id: z.uuid(),
    name: z.string(),
  })
  .readonly();
export type PerformedBy = z.output<typeof PerformedBySchema>;

export const LedgerTransactionIdSchema = z.uuid().brand<"LedgerTransactionId">();
export type LedgerTransactionId = z.output<typeof LedgerTransactionIdSchema>;

export const LedgerKindSchema = z.enum(["SALE", "SALE_RETURN", "PAYMENT", "PAYOUT", "ADJUSTMENT", "INCOME", "EXPENSE", "TRANSFER", "OPENING", "REVERSAL"]);
export type LedgerKind = z.output<typeof LedgerKindSchema>;

export const CashJournalEntrySchema = z
  .object({
    id: LedgerTransactionIdSchema,
    kind: LedgerKindSchema,
    occurredOn: LocalDateSchema,
    cashAccountId: CashAccountIdSchema,
    cashAccountName: z.string(),
    articleId: CashArticleIdSchema.nullable(),
    articleName: z.string().nullable(),
    amount: MoneySchema,
    clientId: ClientIdSchema.nullable(),
    clientName: z.string().nullable(),
    saleId: SaleIdSchema.nullable(),
    counterparty: z.string().nullable(),
    comment: z.string().nullable(),
    performedBy: PerformedBySchema.nullable(),
    reversed: z.boolean(),
    reversalReason: z.string().nullable(),
    reversedBy: PerformedBySchema.nullable(),
    counterCashAccountId: CashAccountIdSchema.nullable(),
    counterCashAccountName: z.string().nullable(),
    canReverse: z.boolean(),
  })
  .readonly();
export type CashJournalEntry = z.output<typeof CashJournalEntrySchema>;

export const CashJournalRequestSchema = z
  .object({
    from: LocalDateSchema,
    to: LocalDateSchema,
    cashAccountIds: z.array(CashAccountIdSchema).readonly().optional(),
    articleIds: z.array(CashArticleIdSchema).readonly().optional(),
    kinds: z.array(LedgerKindSchema).readonly().optional(),
    clientId: ClientIdSchema.nullable().optional(),
    employeeId: EmployeeIdSchema.nullable().optional(),
    includeReversed: z.boolean().optional(),
    limit: z.int32().optional(),
    offset: z.int32().optional(),
  })
  .readonly();
export type CashJournalRequest = z.output<typeof CashJournalRequestSchema>;

export const CashJournalResponseSchema = z
  .object({
    entries: z.array(CashJournalEntrySchema).readonly(),
    count: z.int32(),
    receipts: MoneySchema,
    expenses: MoneySchema,
  })
  .readonly();
export type CashJournalResponse = z.output<typeof CashJournalResponseSchema>;

export const CashOperationRequestSchema = z
  .object({
    cashAccountId: CashAccountIdSchema,
    articleId: CashArticleIdSchema,
    amount: MoneySchema,
    occurredOn: LocalDateSchema,
    counterpartyEmployeeId: EmployeeIdSchema.nullable().optional(),
    counterpartyText: z.string().nullable().optional(),
    comment: z.string().nullable().optional(),
  })
  .readonly();
export type CashOperationRequest = z.output<typeof CashOperationRequestSchema>;

export const CashPaymentInputSchema = z
  .object({
    cashAccountId: CashAccountIdSchema,
    amount: MoneySchema,
  })
  .readonly();
export type CashPaymentInput = z.output<typeof CashPaymentInputSchema>;

export const ChangePasswordRequestSchema = z
  .object({
    oldPassword: z.string(),
    newPassword: z.string(),
  })
  .readonly();
export type ChangePasswordRequest = z.output<typeof ChangePasswordRequestSchema>;

export const ChannelConfigChangeSmsAeroSmsSchema = z
  .object({
    type: z.literal("sms_aero_sms"),
    email: z.string(),
    apiKey: z.string().nullable(),
    sign: z.string(),
  })
  .readonly();
export type ChannelConfigChangeSmsAeroSms = z.output<typeof ChannelConfigChangeSmsAeroSmsSchema>;

export const ChannelConfigChangeSmscSmsSchema = z
  .object({
    type: z.literal("smsc_sms"),
    login: z.string(),
    password: z.string().nullable(),
  })
  .readonly();
export type ChannelConfigChangeSmscSms = z.output<typeof ChannelConfigChangeSmscSmsSchema>;

export const ChannelConfigChangeTelegramBotSchema = z
  .object({
    type: z.literal("telegram_bot"),
    botToken: z.string().nullable(),
  })
  .readonly();
export type ChannelConfigChangeTelegramBot = z.output<typeof ChannelConfigChangeTelegramBotSchema>;

export const ChannelConfigChangeTwilioSmsSchema = z
  .object({
    type: z.literal("twilio_sms"),
    accountSid: z.string(),
    authToken: z.string().nullable(),
    from: z.string(),
  })
  .readonly();
export type ChannelConfigChangeTwilioSms = z.output<typeof ChannelConfigChangeTwilioSmsSchema>;

export const ChannelConfigChangeSchema = z.discriminatedUnion("type", [ChannelConfigChangeSmsAeroSmsSchema, ChannelConfigChangeSmscSmsSchema, ChannelConfigChangeTelegramBotSchema, ChannelConfigChangeTwilioSmsSchema]);
export type ChannelConfigChange = z.output<typeof ChannelConfigChangeSchema>;

export const ChannelSettingsSchemaSmsAeroSmsSchema = z
  .object({
    type: z.literal("sms_aero_sms"),
    email: z.string(),
    sign: z.string(),
    apiKeyMask: z.string(),
  })
  .readonly();
export type ChannelSettingsSchemaSmsAeroSms = z.output<typeof ChannelSettingsSchemaSmsAeroSmsSchema>;

export const ChannelSettingsSchemaSmscSmsSchema = z
  .object({
    type: z.literal("smsc_sms"),
    login: z.string(),
  })
  .readonly();
export type ChannelSettingsSchemaSmscSms = z.output<typeof ChannelSettingsSchemaSmscSmsSchema>;

export const ChannelSettingsSchemaTelegramBotSchema = z
  .object({
    type: z.literal("telegram_bot"),
    tokenMask: z.string(),
    botUsername: z.string(),
  })
  .readonly();
export type ChannelSettingsSchemaTelegramBot = z.output<typeof ChannelSettingsSchemaTelegramBotSchema>;

export const ChannelSettingsSchemaTwilioSmsSchema = z
  .object({
    type: z.literal("twilio_sms"),
    accountSid: z.string(),
    authTokenMask: z.string(),
    from: z.string(),
  })
  .readonly();
export type ChannelSettingsSchemaTwilioSms = z.output<typeof ChannelSettingsSchemaTwilioSmsSchema>;

export const ChannelSettingsSchemaSchema = z.discriminatedUnion("type", [ChannelSettingsSchemaSmsAeroSmsSchema, ChannelSettingsSchemaSmscSmsSchema, ChannelSettingsSchemaTelegramBotSchema, ChannelSettingsSchemaTwilioSmsSchema]);
export type ChannelSettingsSchema = z.output<typeof ChannelSettingsSchemaSchema>;

export const ChannelShareSchemaSchema = z
  .object({
    url: z.string(),
  })
  .readonly();
export type ChannelShareSchema = z.output<typeof ChannelShareSchemaSchema>;

export const ChannelIntegrationSchemaSchema = z
  .object({
    id: ChannelIntegrationIdSchema,
    name: z.string(),
    settings: ChannelSettingsSchemaSchema,
    enabled: z.boolean(),
    share: ChannelShareSchemaSchema.nullable(),
  })
  .readonly();
export type ChannelIntegrationSchema = z.output<typeof ChannelIntegrationSchemaSchema>;

export const ChannelListResponseSchema = z
  .object({
    channels: z.array(ChannelIntegrationSchemaSchema).readonly(),
  })
  .readonly();
export type ChannelListResponse = z.output<typeof ChannelListResponseSchema>;

export const ChannelProviderSchemaSchema = z.enum(["smsc_sms", "sms_aero_sms", "telegram_bot", "twilio_sms"]);
export type ChannelProviderSchema = z.output<typeof ChannelProviderSchemaSchema>;

export const ClientAppAccessStatusSchema = z.enum(["NOT_INVITED", "INVITED", "CONNECTED", "NOT_ME", "DISABLED"]);
export type ClientAppAccessStatus = z.output<typeof ClientAppAccessStatusSchema>;

export const ClientAppBulkInviteRequestSchema = z
  .object({
    groupIds: z.array(GroupIdSchema).readonly().nullable().optional(),
  })
  .readonly();
export type ClientAppBulkInviteRequest = z.output<typeof ClientAppBulkInviteRequestSchema>;

export const ClientAppBulkInviteResponseSchema = z
  .object({
    invited: z.int32(),
    notified: z.boolean(),
  })
  .readonly();
export type ClientAppBulkInviteResponse = z.output<typeof ClientAppBulkInviteResponseSchema>;

export const InstantSchema = z.iso.datetime({ offset: true }).brand<"Instant">();
export type Instant = z.output<typeof InstantSchema>;

export const ClientAppPhoneAccessSchemaSchema = z
  .object({
    phone: z.string(),
    status: ClientAppAccessStatusSchema,
    invitedAt: InstantSchema.nullable(),
    inviteChannel: z.string().nullable(),
    statusChangedAt: InstantSchema.nullable(),
    lastSeenAt: InstantSchema.nullable(),
    remindAvailableAt: InstantSchema.nullable(),
  })
  .readonly();
export type ClientAppPhoneAccessSchema = z.output<typeof ClientAppPhoneAccessSchemaSchema>;

export const ClientAppClientAccessResponseSchema = z
  .object({
    enabled: z.boolean(),
    phones: z.array(ClientAppPhoneAccessSchemaSchema).readonly(),
  })
  .readonly();
export type ClientAppClientAccessResponse = z.output<typeof ClientAppClientAccessResponseSchema>;

export const ClientAppClientRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type ClientAppClientRequest = z.output<typeof ClientAppClientRequestSchema>;

export const ClientAppInvitePreviewResponseSchema = z
  .object({
    ready: z.int32(),
    withoutPhone: z.int32(),
  })
  .readonly();
export type ClientAppInvitePreviewResponse = z.output<typeof ClientAppInvitePreviewResponseSchema>;

export const ClientAppInviteResponseSchema = z
  .object({
    notified: z.boolean(),
  })
  .readonly();
export type ClientAppInviteResponse = z.output<typeof ClientAppInviteResponseSchema>;

export const ClientAppPhoneRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    phone: z.string(),
  })
  .readonly();
export type ClientAppPhoneRequest = z.output<typeof ClientAppPhoneRequestSchema>;

export const ClientAppSettingsResponseSchema = z
  .object({
    enabled: z.boolean(),
    codeTransportAvailable: z.boolean(),
  })
  .readonly();
export type ClientAppSettingsResponse = z.output<typeof ClientAppSettingsResponseSchema>;

export const ScheduleGroupSchemaSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string(),
  })
  .readonly();
export type ScheduleGroupSchema = z.output<typeof ScheduleGroupSchemaSchema>;

export const ClientAttendanceItemSchemaSchema = z
  .object({
    sessionId: SessionIdSchema,
    group: ScheduleGroupSchemaSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    presence: AttendancePresenceSchema,
    labels: z.array(AttendanceLabelSchemaSchema).readonly(),
  })
  .readonly();
export type ClientAttendanceItemSchema = z.output<typeof ClientAttendanceItemSchemaSchema>;

export const ClientAttendanceRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    from: LocalDateSchema,
    to: LocalDateSchema,
  })
  .readonly();
export type ClientAttendanceRequest = z.output<typeof ClientAttendanceRequestSchema>;

export const ClientAttendanceResponseSchema = z
  .object({
    items: z.array(ClientAttendanceItemSchemaSchema).readonly(),
  })
  .readonly();
export type ClientAttendanceResponse = z.output<typeof ClientAttendanceResponseSchema>;

export const ClientCardSectionsResponseSchema = z
  .object({
    tasks: z.boolean(),
    notes: z.boolean(),
    chat: z.boolean(),
    documents: z.boolean(),
  })
  .readonly();
export type ClientCardSectionsResponse = z.output<typeof ClientCardSectionsResponseSchema>;

export const ClientContactIdSchema = z.uuid().brand<"ClientContactId">();
export type ClientContactId = z.output<typeof ClientContactIdSchema>;

export const ClientContactSchemaSchema = z
  .object({
    id: ClientContactIdSchema,
    type: ContactTypeSchema,
    value: z.string(),
    label: z.string().nullable(),
    isPrimary: z.boolean(),
  })
  .readonly();
export type ClientContactSchema = z.output<typeof ClientContactSchemaSchema>;

export const ClientChannelSchemaSchema = z
  .object({
    id: ChannelIntegrationIdSchema,
    name: z.string(),
    provider: ChannelProviderSchemaSchema,
    available: z.boolean(),
    contacts: z.array(ClientContactSchemaSchema).readonly(),
  })
  .readonly();
export type ClientChannelSchema = z.output<typeof ClientChannelSchemaSchema>;

export const ClientChannelsRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type ClientChannelsRequest = z.output<typeof ClientChannelsRequestSchema>;

export const ClientChannelsResponseSchema = z
  .object({
    channels: z.array(ClientChannelSchemaSchema).readonly(),
  })
  .readonly();
export type ClientChannelsResponse = z.output<typeof ClientChannelsResponseSchema>;

export const ClientContactInputInputSchema = z
  .object({
    type: ContactTypeSchema,
    value: z.string(),
    label: z.string().nullable().optional(),
    isPrimary: z.boolean().optional(),
  })
  .readonly();
export type ClientContactInputInput = z.output<typeof ClientContactInputInputSchema>;

export const ClientDebtSchemaSchema = z
  .object({
    saleId: SaleIdSchema,
    soldOn: LocalDateSchema,
    debt: MoneySchema,
  })
  .readonly();
export type ClientDebtSchema = z.output<typeof ClientDebtSchemaSchema>;

export const ClientDetailRequestSchema = z
  .object({
    id: ClientIdSchema,
  })
  .readonly();
export type ClientDetailRequest = z.output<typeof ClientDetailRequestSchema>;

export const ClientDocSchema = z
  .object({
    id: ClientDocIdSchema,
    uploadId: UploadIdSchema,
    name: z.string(),
    createdAt: InstantSchema,
  })
  .readonly();
export type ClientDoc = z.output<typeof ClientDocSchema>;

export const ClientGroupSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string(),
  })
  .readonly();
export type ClientGroup = z.output<typeof ClientGroupSchema>;

export const ClientStateSchema = z.enum(["ACTIVE", "ARCHIVED"]);
export type ClientState = z.output<typeof ClientStateSchema>;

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

export const LeadSourceIdSchema = z.uuid().brand<"LeadSourceId">();
export type LeadSourceId = z.output<typeof LeadSourceIdSchema>;

export const ClientDetailResponseSchema = z
  .object({
    id: ClientIdSchema,
    name: z.string(),
    createdAt: InstantSchema,
    avatarId: UploadIdSchema.nullable(),
    birthday: LocalDateSchema.nullable(),
    gender: GenderSchema,
    groups: z.array(ClientGroupSchema).readonly(),
    balance: MoneySchema,
    docs: z.array(ClientDocSchema).readonly(),
    leadSourceId: LeadSourceIdSchema.nullable(),
    customFields: z.array(CustomFieldValueSchema).readonly(),
    contacts: z.array(ClientContactSchemaSchema).readonly(),
    state: ClientStateSchema,
    medicalCertificate: MedicalCertificateSchemaSchema.nullable(),
  })
  .readonly();
export type ClientDetailResponse = z.output<typeof ClientDetailResponseSchema>;

export const ClientExportRequestSchema = z
  .object({
    fields: z.array(z.string()).readonly(),
  })
  .readonly();
export type ClientExportRequest = z.output<typeof ClientExportRequestSchema>;

export const ImportTargetBalanceSchema = z
  .object({
    type: z.literal("balance"),
  })
  .readonly();
export type ImportTargetBalance = z.output<typeof ImportTargetBalanceSchema>;

export const ImportTargetBirthdaySchema = z
  .object({
    type: z.literal("birthday"),
  })
  .readonly();
export type ImportTargetBirthday = z.output<typeof ImportTargetBirthdaySchema>;

export const ImportTargetCustomFieldSchema = z
  .object({
    type: z.literal("custom_field"),
    key: CustomFieldKeySchema,
  })
  .readonly();
export type ImportTargetCustomField = z.output<typeof ImportTargetCustomFieldSchema>;

export const ImportTargetGenderSchema = z
  .object({
    type: z.literal("gender"),
  })
  .readonly();
export type ImportTargetGender = z.output<typeof ImportTargetGenderSchema>;

export const ImportTargetLeadSourceSchema = z
  .object({
    type: z.literal("lead_source"),
  })
  .readonly();
export type ImportTargetLeadSource = z.output<typeof ImportTargetLeadSourceSchema>;

export const ImportTargetNameSchema = z
  .object({
    type: z.literal("name"),
  })
  .readonly();
export type ImportTargetName = z.output<typeof ImportTargetNameSchema>;

export const ImportTargetSkipSchema = z
  .object({
    type: z.literal("skip"),
  })
  .readonly();
export type ImportTargetSkip = z.output<typeof ImportTargetSkipSchema>;

export const ImportTargetSchema = z.discriminatedUnion("type", [ImportTargetBalanceSchema, ImportTargetBirthdaySchema, ImportTargetCustomFieldSchema, ImportTargetGenderSchema, ImportTargetLeadSourceSchema, ImportTargetNameSchema, ImportTargetSkipSchema]);
export type ImportTarget = z.output<typeof ImportTargetSchema>;

export const ColumnMappingSchema = z
  .object({
    sourceColumn: z.string(),
    target: ImportTargetSchema,
  })
  .readonly();
export type ColumnMapping = z.output<typeof ColumnMappingSchema>;

export const LeadSourceActionCreateNewSchema = z
  .object({
    type: z.literal("create_new"),
    name: z.string().trim().min(1),
  })
  .readonly();
export type LeadSourceActionCreateNew = z.output<typeof LeadSourceActionCreateNewSchema>;

export const LeadSourceActionSkipSchema = z
  .object({
    type: z.literal("skip"),
  })
  .readonly();
export type LeadSourceActionSkip = z.output<typeof LeadSourceActionSkipSchema>;

export const LeadSourceActionUseExistingSchema = z
  .object({
    type: z.literal("use_existing"),
    id: LeadSourceIdSchema,
  })
  .readonly();
export type LeadSourceActionUseExisting = z.output<typeof LeadSourceActionUseExistingSchema>;

export const LeadSourceActionSchema = z.discriminatedUnion("type", [LeadSourceActionCreateNewSchema, LeadSourceActionSkipSchema, LeadSourceActionUseExistingSchema]);
export type LeadSourceAction = z.output<typeof LeadSourceActionSchema>;

export const ClientImportCommitRequestSchema = z
  .object({
    uploadId: UploadIdSchema,
    columnMapping: z.array(ColumnMappingSchema).readonly(),
    defaultGender: GenderSchema,
    genderMapping: z.record(z.string(), GenderSchema).readonly().optional(),
    leadSourceMapping: z.record(z.string(), LeadSourceActionSchema).readonly().optional(),
    dateFormat: z.string().nullable().optional(),
    dryRun: z.boolean(),
  })
  .readonly();
export type ClientImportCommitRequest = z.output<typeof ClientImportCommitRequestSchema>;

export const ClientImportCommitResponseCreatedLeadSourceSchema = z
  .object({
    id: LeadSourceIdSchema,
    name: z.string(),
  })
  .readonly();
export type ClientImportCommitResponseCreatedLeadSource = z.output<typeof ClientImportCommitResponseCreatedLeadSourceSchema>;

export const ClientImportCommitResponseStatusSchema = z.enum(["OK", "ERROR"]);
export type ClientImportCommitResponseStatus = z.output<typeof ClientImportCommitResponseStatusSchema>;

export const ClientImportCommitResponseRowResultSchema = z
  .object({
    rowNumber: z.int32(),
    status: ClientImportCommitResponseStatusSchema,
    errors: z.array(z.string()).readonly(),
  })
  .readonly();
export type ClientImportCommitResponseRowResult = z.output<typeof ClientImportCommitResponseRowResultSchema>;

export const ClientImportCommitResponseSchema = z
  .object({
    totalRows: z.int32(),
    imported: z.int32(),
    skipped: z.int32(),
    rows: z.array(ClientImportCommitResponseRowResultSchema).readonly(),
    createdLeadSources: z.array(ClientImportCommitResponseCreatedLeadSourceSchema).readonly(),
  })
  .readonly();
export type ClientImportCommitResponse = z.output<typeof ClientImportCommitResponseSchema>;

export const ClientImportParseRequestSchema = z
  .object({
    uploadId: UploadIdSchema,
  })
  .readonly();
export type ClientImportParseRequest = z.output<typeof ClientImportParseRequestSchema>;

export const ClientImportParseResponseSchema = z
  .object({
    originalName: z.string(),
    totalRows: z.int32(),
    columns: z.array(z.string()).readonly(),
    sampleRows: z.array(z.array(z.string().nullable()).readonly()).readonly(),
    uniqueValuesPerColumn: z.record(z.string(), z.array(z.string()).readonly()).readonly(),
  })
  .readonly();
export type ClientImportParseResponse = z.output<typeof ClientImportParseResponseSchema>;

export const ClientLedgerEntrySchema = z
  .object({
    id: LedgerTransactionIdSchema,
    kind: LedgerKindSchema,
    occurredOn: LocalDateSchema,
    createdAt: InstantSchema,
    amount: MoneySchema,
    balanceAfter: MoneySchema,
    fromAdvance: MoneySchema,
    performedBy: PerformedBySchema.nullable(),
    comment: z.string().nullable(),
    saleId: SaleIdSchema.nullable(),
    reversed: z.boolean(),
  })
  .readonly();
export type ClientLedgerEntry = z.output<typeof ClientLedgerEntrySchema>;

export const ClientLedgerRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type ClientLedgerRequest = z.output<typeof ClientLedgerRequestSchema>;

export const ClientLedgerResponseSchema = z
  .object({
    balance: MoneySchema,
    advance: MoneySchema,
    debt: MoneySchema,
    entries: z.array(ClientLedgerEntrySchema).readonly(),
    salesWithDebt: z.array(ClientDebtSchemaSchema).readonly(),
  })
  .readonly();
export type ClientLedgerResponse = z.output<typeof ClientLedgerResponseSchema>;

export const EndingSoonReasonSchema = z.enum(["BY_DATE", "BY_SESSIONS"]);
export type EndingSoonReason = z.output<typeof EndingSoonReasonSchema>;

export const TermPositionSchema = z.enum(["NOT_STARTED", "IN_TERM", "EXPIRED"]);
export type TermPosition = z.output<typeof TermPositionSchema>;

export const ClientListMembershipStateActiveSchema = z
  .object({
    type: z.literal("active"),
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    termPosition: TermPositionSchema,
    endingSoon: z.array(EndingSoonReasonSchema).readonly(),
    closePending: z.boolean(),
  })
  .readonly();
export type ClientListMembershipStateActive = z.output<typeof ClientListMembershipStateActiveSchema>;

export const ClientListMembershipStateInactiveSchema = z
  .object({
    type: z.literal("inactive"),
    activationMode: ActivationModeSchema,
    activateOn: LocalDateSchema.nullable(),
  })
  .readonly();
export type ClientListMembershipStateInactive = z.output<typeof ClientListMembershipStateInactiveSchema>;

export const ClientListMembershipStateSchema = z.discriminatedUnion("type", [ClientListMembershipStateActiveSchema, ClientListMembershipStateInactiveSchema]);
export type ClientListMembershipState = z.output<typeof ClientListMembershipStateSchema>;

export const MembershipIdSchema = z.uuid().brand<"MembershipId">();
export type MembershipId = z.output<typeof MembershipIdSchema>;

export const ClientListMembershipSchema = z
  .object({
    id: MembershipIdSchema,
    name: z.string(),
    sessionsTotal: z.int32().nullable(),
    sessionsRemaining: z.int32().nullable(),
    state: ClientListMembershipStateSchema,
  })
  .readonly();
export type ClientListMembership = z.output<typeof ClientListMembershipSchema>;

export const ClientListItemSchema = z
  .object({
    id: ClientIdSchema,
    name: z.string(),
    avatarId: UploadIdSchema.nullable(),
    birthday: LocalDateSchema.nullable(),
    gender: GenderSchema,
    groups: z.array(ClientGroupSchema).readonly(),
    balance: MoneySchema,
    customFields: z.array(CustomFieldValueSchema).readonly(),
    contacts: z.array(ClientContactSchemaSchema).readonly(),
    state: ClientStateSchema,
    memberships: z.array(ClientListMembershipSchema).readonly(),
    unpaidSessions: z.int32(),
    medicalCertificate: MedicalCertificateStateSchemaSchema.nullable(),
    medicalCertificatePending: z.boolean(),
  })
  .readonly();
export type ClientListItem = z.output<typeof ClientListItemSchema>;

export const ClientSortFieldSchema = z.enum(["NAME", "BALANCE", "BIRTHDAY", "NEXT_BIRTHDAY", "MEDICAL_CERTIFICATE"]);
export type ClientSortField = z.output<typeof ClientSortFieldSchema>;

export const SortDirectionSchemaSchema = z.enum(["Asc", "Desc"]);
export type SortDirectionSchema = z.output<typeof SortDirectionSchemaSchema>;

export const ClientSortSchema = z
  .object({
    field: ClientSortFieldSchema,
    direction: SortDirectionSchemaSchema.optional(),
  })
  .readonly();
export type ClientSort = z.output<typeof ClientSortSchema>;

export const MedicalCertificateFilterSchema = z.enum(["MISSING", "EXPIRING", "EXPIRED", "PENDING"]);
export type MedicalCertificateFilter = z.output<typeof MedicalCertificateFilterSchema>;

export const DateRangeSchema = z
  .object({
    from: LocalDateSchema,
    to: LocalDateSchema,
  })
  .readonly();
export type DateRange = z.output<typeof DateRangeSchema>;

export const ClientListRequestSchema = z
  .object({
    name: z.string().nullable().optional(),
    archived: z.boolean().optional(),
    limit: z.int32().optional(),
    offset: z.int32().optional(),
    sortField: ClientSortFieldSchema.optional(),
    sortDirection: SortDirectionSchemaSchema.optional(),
    gender: GenderSchema.nullable().optional(),
    hasDebt: z.boolean().optional(),
    noGroup: z.boolean().optional(),
    groupId: GroupIdSchema.nullable().optional(),
    birthday: DateRangeSchema.nullable().optional(),
    sort: z.array(ClientSortSchema).readonly().nullable().optional(),
    medicalCertificate: MedicalCertificateFilterSchema.nullable().optional(),
  })
  .readonly();
export type ClientListRequest = z.output<typeof ClientListRequestSchema>;

export const ClientListResponseSchema = z
  .object({
    clients: z.array(ClientListItemSchema).readonly(),
    total: z.int32(),
  })
  .readonly();
export type ClientListResponse = z.output<typeof ClientListResponseSchema>;

export const ClientNoteIdSchema = z.uuid().brand<"ClientNoteId">();
export type ClientNoteId = z.output<typeof ClientNoteIdSchema>;

export const ClientNoteSchemaSchema = z
  .object({
    id: ClientNoteIdSchema,
    text: z.string().max(2000),
    author: PerformedBySchema,
    createdAt: InstantSchema,
    updatedAt: InstantSchema.nullable(),
  })
  .readonly();
export type ClientNoteSchema = z.output<typeof ClientNoteSchemaSchema>;

export const ClientNotesListRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type ClientNotesListRequest = z.output<typeof ClientNotesListRequestSchema>;

export const ClientNotesListResponseSchema = z
  .object({
    notes: z.array(ClientNoteSchemaSchema).readonly(),
  })
  .readonly();
export type ClientNotesListResponse = z.output<typeof ClientNotesListResponseSchema>;

export const ClientUnpaidSessionsRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type ClientUnpaidSessionsRequest = z.output<typeof ClientUnpaidSessionsRequestSchema>;

export const JsonValueSchema = z.json();
export type JsonValue = z.output<typeof JsonValueSchema>;

export const SortStateSchemaSchema = z
  .object({
    columnId: z.string(),
    direction: SortDirectionSchemaSchema,
  })
  .readonly();
export type SortStateSchema = z.output<typeof SortStateSchemaSchema>;

export const SavedViewSchemaSchema = z
  .object({
    id: z.string(),
    name: z.string(),
    filterJson: JsonValueSchema,
    sort: SortStateSchemaSchema.nullable(),
  })
  .readonly();
export type SavedViewSchema = z.output<typeof SavedViewSchemaSchema>;

export const ClientsDisplaySettingsSchema = z
  .object({
    columns: z.array(z.string()).readonly(),
    sort: SortStateSchemaSchema.nullable(),
    savedViews: z.array(SavedViewSchemaSchema).readonly(),
  })
  .readonly();
export type ClientsDisplaySettings = z.output<typeof ClientsDisplaySettingsSchema>;

export const SavedViewSchemaInputSchema = z
  .object({
    id: z.string(),
    name: z.string(),
    filterJson: JsonValueSchema,
    sort: SortStateSchemaSchema.nullable().optional(),
  })
  .readonly();
export type SavedViewSchemaInput = z.output<typeof SavedViewSchemaInputSchema>;

export const ClientsDisplaySettingsInputSchema = z
  .object({
    columns: z.array(z.string()).readonly().optional(),
    sort: SortStateSchemaSchema.nullable().optional(),
    savedViews: z.array(SavedViewSchemaInputSchema).readonly().optional(),
  })
  .readonly();
export type ClientsDisplaySettingsInput = z.output<typeof ClientsDisplaySettingsInputSchema>;

export const CloseMembershipRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
  })
  .readonly();
export type CloseMembershipRequest = z.output<typeof CloseMembershipRequestSchema>;

export const CloseModeSchema = z.enum(["MANUAL", "ON_LAST_SESSION", "ON_EXPIRY"]);
export type CloseMode = z.output<typeof CloseModeSchema>;

export const CloseReasonSchema = z.enum(["MANUAL", "LAST_SESSION", "EXPIRY"]);
export type CloseReason = z.output<typeof CloseReasonSchema>;

export const CompleteSessionRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
  })
  .readonly();
export type CompleteSessionRequest = z.output<typeof CompleteSessionRequestSchema>;

export const ConfirmEmailRequestSchema = z
  .object({
    token: z.string(),
  })
  .readonly();
export type ConfirmEmailRequest = z.output<typeof ConfirmEmailRequestSchema>;

export const EmailConfirmationStatusSchema = z.enum(["confirmed", "already_confirmed"]);
export type EmailConfirmationStatus = z.output<typeof EmailConfirmationStatusSchema>;

export const ConfirmEmailResponseSchema = z
  .object({
    status: EmailConfirmationStatusSchema,
  })
  .readonly();
export type ConfirmEmailResponse = z.output<typeof ConfirmEmailResponseSchema>;

export const ConfirmMedicalCertificateRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    validUntil: LocalDateSchema,
  })
  .readonly();
export type ConfirmMedicalCertificateRequest = z.output<typeof ConfirmMedicalCertificateRequestSchema>;

export const ConversationRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type ConversationRequest = z.output<typeof ConversationRequestSchema>;

export const MessageIdSchema = z.uuid().brand<"MessageId">();
export type MessageId = z.output<typeof MessageIdSchema>;

export const MessageSchemaInboundSchema = z
  .object({
    type: z.literal("inbound"),
    id: MessageIdSchema,
    body: z.string(),
    createdAt: z.string(),
    receivedVia: ChannelIntegrationIdSchema,
  })
  .readonly();
export type MessageSchemaInbound = z.output<typeof MessageSchemaInboundSchema>;

export const DeliveryStateSchemaSchema = z.enum(["PENDING", "SENT", "FAILED"]);
export type DeliveryStateSchema = z.output<typeof DeliveryStateSchemaSchema>;

export const DeliverySchemaSchema = z
  .object({
    channelIntegrationId: ChannelIntegrationIdSchema,
    state: DeliveryStateSchemaSchema,
    errorMessage: z.string().nullable(),
  })
  .readonly();
export type DeliverySchema = z.output<typeof DeliverySchemaSchema>;

export const MessageSchemaOutboundSchema = z
  .object({
    type: z.literal("outbound"),
    id: MessageIdSchema,
    body: z.string(),
    createdAt: z.string(),
    authorEmployeeId: EmployeeIdSchema.nullable(),
    deliveries: z.array(DeliverySchemaSchema).readonly(),
  })
  .readonly();
export type MessageSchemaOutbound = z.output<typeof MessageSchemaOutboundSchema>;

export const MessageSchemaSchema = z.discriminatedUnion("type", [MessageSchemaInboundSchema, MessageSchemaOutboundSchema]);
export type MessageSchema = z.output<typeof MessageSchemaSchema>;

export const ConversationResponseSchema = z
  .object({
    clientId: ClientIdSchema,
    messages: z.array(MessageSchemaSchema).readonly(),
  })
  .readonly();
export type ConversationResponse = z.output<typeof ConversationResponseSchema>;

export const CreateAttendanceLabelRequestSchema = z
  .object({
    id: AttendanceLabelIdSchema,
    name: z.string(),
    scope: AttendanceLabelScopeSchema,
  })
  .readonly();
export type CreateAttendanceLabelRequest = z.output<typeof CreateAttendanceLabelRequestSchema>;

export const NewChannelConfigSmsAeroSmsSchema = z
  .object({
    type: z.literal("sms_aero_sms"),
    email: z.string(),
    apiKey: z.string(),
    sign: z.string(),
  })
  .readonly();
export type NewChannelConfigSmsAeroSms = z.output<typeof NewChannelConfigSmsAeroSmsSchema>;

export const NewChannelConfigSmscSmsSchema = z
  .object({
    type: z.literal("smsc_sms"),
    login: z.string(),
    password: z.string(),
  })
  .readonly();
export type NewChannelConfigSmscSms = z.output<typeof NewChannelConfigSmscSmsSchema>;

export const NewChannelConfigTelegramBotSchema = z
  .object({
    type: z.literal("telegram_bot"),
    botToken: z.string(),
  })
  .readonly();
export type NewChannelConfigTelegramBot = z.output<typeof NewChannelConfigTelegramBotSchema>;

export const NewChannelConfigTwilioSmsSchema = z
  .object({
    type: z.literal("twilio_sms"),
    accountSid: z.string(),
    authToken: z.string(),
    from: z.string(),
  })
  .readonly();
export type NewChannelConfigTwilioSms = z.output<typeof NewChannelConfigTwilioSmsSchema>;

export const NewChannelConfigSchema = z.discriminatedUnion("type", [NewChannelConfigSmsAeroSmsSchema, NewChannelConfigSmscSmsSchema, NewChannelConfigTelegramBotSchema, NewChannelConfigTwilioSmsSchema]);
export type NewChannelConfig = z.output<typeof NewChannelConfigSchema>;

export const CreateChannelIntegrationRequestSchema = z
  .object({
    id: ChannelIntegrationIdSchema,
    name: z.string().trim().min(1),
    config: NewChannelConfigSchema,
  })
  .readonly();
export type CreateChannelIntegrationRequest = z.output<typeof CreateChannelIntegrationRequestSchema>;

export const CreateClientRequestSchema = z
  .object({
    id: ClientIdSchema,
    name: z.string().trim().min(1),
    avatarId: UploadIdSchema.nullable().optional(),
    birthday: LocalDateSchema.nullable().optional(),
    gender: GenderSchema,
    leadSourceId: LeadSourceIdSchema.nullable().optional(),
    customFields: z.array(CustomFieldValueSchema).readonly().optional(),
    contacts: z.array(ClientContactInputInputSchema).readonly().optional(),
  })
  .readonly();
export type CreateClientRequest = z.output<typeof CreateClientRequestSchema>;

export const DisciplineIdSchema = z.uuid().brand<"DisciplineId">();
export type DisciplineId = z.output<typeof DisciplineIdSchema>;

export const CreateDisciplineRequestSchema = z
  .object({
    id: DisciplineIdSchema,
    name: z.string().trim().min(1),
  })
  .readonly();
export type CreateDisciplineRequest = z.output<typeof CreateDisciplineRequestSchema>;

export const CreateEmployeeRequestSchema = z
  .object({
    id: EmployeeIdSchema,
    name: z.string().trim().min(1),
    phoneNo: z.string().nullable().optional(),
    email: z.string().nullable().optional(),
    avatarId: UploadIdSchema.nullable().optional(),
    roleIds: z.array(z.uuid()).readonly().optional(),
    grantedPermissions: z.array(UserPermissionSchema).readonly().optional(),
    revokedPermissions: z.array(UserPermissionSchema).readonly().optional(),
    allBranchesAccess: z.boolean().optional(),
    branchIds: z.array(BranchIdSchema).readonly().optional(),
  })
  .readonly();
export type CreateEmployeeRequest = z.output<typeof CreateEmployeeRequestSchema>;

export const HallIdSchema = z.uuid().brand<"HallId">();
export type HallId = z.output<typeof HallIdSchema>;

export const CreateHallRequestSchema = z
  .object({
    id: HallIdSchema,
    name: z.string().trim().min(1),
  })
  .readonly();
export type CreateHallRequest = z.output<typeof CreateHallRequestSchema>;

export const CreateLeadSourceRequestSchema = z
  .object({
    id: LeadSourceIdSchema,
    name: z.string().trim().min(1),
    description: z.string().optional(),
  })
  .readonly();
export type CreateLeadSourceRequest = z.output<typeof CreateLeadSourceRequestSchema>;

export const CreateRoleRequestSchema = z
  .object({
    id: z.uuid(),
    name: z.string().trim().min(1),
    permissions: z.array(UserPermissionSchema).readonly(),
  })
  .readonly();
export type CreateRoleRequest = z.output<typeof CreateRoleRequestSchema>;

export const PaymentInputSchema = z
  .object({
    cash: z.array(CashPaymentInputSchema).readonly().optional(),
    fromAdvance: MoneySchema.nullable().optional(),
  })
  .readonly();
export type PaymentInput = z.output<typeof PaymentInputSchema>;

export const SaleItemInputSchema = z
  .object({
    name: z.string(),
    quantity: z.int32(),
    unitPrice: MoneySchema,
  })
  .readonly();
export type SaleItemInput = z.output<typeof SaleItemInputSchema>;

export const CreateSaleRequestSchema = z
  .object({
    id: SaleIdSchema,
    clientId: ClientIdSchema,
    soldOn: LocalDateSchema,
    items: z.array(SaleItemInputSchema).readonly(),
    payment: PaymentInputSchema.nullable().optional(),
  })
  .readonly();
export type CreateSaleRequest = z.output<typeof CreateSaleRequestSchema>;

export const ScheduleWidgetIdSchema = z.uuid().brand<"ScheduleWidgetId">();
export type ScheduleWidgetId = z.output<typeof ScheduleWidgetIdSchema>;

export const CreateScheduleWidgetRequestSchema = z
  .object({
    id: ScheduleWidgetIdSchema,
    name: z.string().trim().min(1),
    enabled: z.boolean().optional(),
    horizon: z.int32().min(7).max(90).optional(),
    showCoaches: z.boolean().optional(),
    showHall: z.boolean().optional(),
    showDisciplines: z.boolean().optional(),
    excludedGroupIds: z.array(GroupIdSchema).readonly().optional(),
  })
  .readonly();
export type CreateScheduleWidgetRequest = z.output<typeof CreateScheduleWidgetRequestSchema>;

export const CreateSessionRequestSchema = z
  .object({
    id: SessionIdSchema,
    groupId: GroupIdSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hallId: HallIdSchema,
    employeeIds: z.array(EmployeeIdSchema).readonly(),
    notes: z.string().nullable().optional(),
  })
  .readonly();
export type CreateSessionRequest = z.output<typeof CreateSessionRequestSchema>;

export const DurationUnitSchema = z.enum(["DAYS", "MONTHS"]);
export type DurationUnit = z.output<typeof DurationUnitSchema>;

export const CreateTariffPlanRequestSchema = z
  .object({
    id: TariffPlanIdSchema,
    name: z.string().trim().min(1),
    sessions: z.int32().positive().nullable(),
    durationValue: z.int32().positive(),
    durationUnit: DurationUnitSchema,
    price: MoneySchema,
  })
  .readonly();
export type CreateTariffPlanRequest = z.output<typeof CreateTariffPlanRequestSchema>;

export const CreateTaskRequestSchema = z
  .object({
    id: TaskIdSchema,
    title: z.string().trim().min(1),
    description: z.string(),
    clientId: ClientIdSchema.nullable(),
    dueDate: InstantSchema.nullable(),
    dueDateEnd: InstantSchema.nullable(),
    assigneeId: EmployeeIdSchema.nullable().optional(),
  })
  .readonly();
export type CreateTaskRequest = z.output<typeof CreateTaskRequestSchema>;

export const CustomFieldDefinitionBooleanSchema = z
  .object({
    fieldType: z.literal("boolean"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
  })
  .readonly();
export type CustomFieldDefinitionBoolean = z.output<typeof CustomFieldDefinitionBooleanSchema>;

export const CustomFieldDefinitionDateSchema = z
  .object({
    fieldType: z.literal("date"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
  })
  .readonly();
export type CustomFieldDefinitionDate = z.output<typeof CustomFieldDefinitionDateSchema>;

export const CustomFieldDefinitionEmailSchema = z
  .object({
    fieldType: z.literal("email"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
  })
  .readonly();
export type CustomFieldDefinitionEmail = z.output<typeof CustomFieldDefinitionEmailSchema>;

export const CustomFieldDefinitionNumberSchema = z
  .object({
    fieldType: z.literal("number"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
    minValue: z.int().nullable(),
    maxValue: z.int().nullable(),
  })
  .readonly();
export type CustomFieldDefinitionNumber = z.output<typeof CustomFieldDefinitionNumberSchema>;

export const CustomFieldDefinitionPhoneSchema = z
  .object({
    fieldType: z.literal("phone"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
  })
  .readonly();
export type CustomFieldDefinitionPhone = z.output<typeof CustomFieldDefinitionPhoneSchema>;

export const CustomFieldDefinitionSelectSchema = z
  .object({
    fieldType: z.literal("select"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
    options: z.array(z.string()).readonly(),
  })
  .readonly();
export type CustomFieldDefinitionSelect = z.output<typeof CustomFieldDefinitionSelectSchema>;

export const CustomFieldDefinitionTextSchema = z
  .object({
    fieldType: z.literal("text"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
    minLength: z.int32().nullable(),
    maxLength: z.int32().nullable(),
  })
  .readonly();
export type CustomFieldDefinitionText = z.output<typeof CustomFieldDefinitionTextSchema>;

export const CustomFieldDefinitionUrlSchema = z
  .object({
    fieldType: z.literal("url"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean(),
    isSearchable: z.boolean(),
    isSortable: z.boolean(),
  })
  .readonly();
export type CustomFieldDefinitionUrl = z.output<typeof CustomFieldDefinitionUrlSchema>;

export const CustomFieldDefinitionSchema = z.discriminatedUnion("fieldType", [CustomFieldDefinitionBooleanSchema, CustomFieldDefinitionDateSchema, CustomFieldDefinitionEmailSchema, CustomFieldDefinitionNumberSchema, CustomFieldDefinitionPhoneSchema, CustomFieldDefinitionSelectSchema, CustomFieldDefinitionTextSchema, CustomFieldDefinitionUrlSchema]);
export type CustomFieldDefinition = z.output<typeof CustomFieldDefinitionSchema>;

export const CustomFieldDefinitionBooleanInputSchema = z
  .object({
    fieldType: z.literal("boolean"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
  })
  .readonly();
export type CustomFieldDefinitionBooleanInput = z.output<typeof CustomFieldDefinitionBooleanInputSchema>;

export const CustomFieldDefinitionDateInputSchema = z
  .object({
    fieldType: z.literal("date"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
  })
  .readonly();
export type CustomFieldDefinitionDateInput = z.output<typeof CustomFieldDefinitionDateInputSchema>;

export const CustomFieldDefinitionEmailInputSchema = z
  .object({
    fieldType: z.literal("email"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
  })
  .readonly();
export type CustomFieldDefinitionEmailInput = z.output<typeof CustomFieldDefinitionEmailInputSchema>;

export const CustomFieldDefinitionNumberInputSchema = z
  .object({
    fieldType: z.literal("number"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
    minValue: z.int().nullable().optional(),
    maxValue: z.int().nullable().optional(),
  })
  .readonly();
export type CustomFieldDefinitionNumberInput = z.output<typeof CustomFieldDefinitionNumberInputSchema>;

export const CustomFieldDefinitionPhoneInputSchema = z
  .object({
    fieldType: z.literal("phone"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
  })
  .readonly();
export type CustomFieldDefinitionPhoneInput = z.output<typeof CustomFieldDefinitionPhoneInputSchema>;

export const CustomFieldDefinitionSelectInputSchema = z
  .object({
    fieldType: z.literal("select"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
    options: z.array(z.string()).readonly().optional(),
  })
  .readonly();
export type CustomFieldDefinitionSelectInput = z.output<typeof CustomFieldDefinitionSelectInputSchema>;

export const CustomFieldDefinitionTextInputSchema = z
  .object({
    fieldType: z.literal("text"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
    minLength: z.int32().nullable().optional(),
    maxLength: z.int32().nullable().optional(),
  })
  .readonly();
export type CustomFieldDefinitionTextInput = z.output<typeof CustomFieldDefinitionTextInputSchema>;

export const CustomFieldDefinitionUrlInputSchema = z
  .object({
    fieldType: z.literal("url"),
    fieldKey: CustomFieldKeySchema,
    label: z.string(),
    isRequired: z.boolean().optional(),
    isSearchable: z.boolean().optional(),
    isSortable: z.boolean().optional(),
  })
  .readonly();
export type CustomFieldDefinitionUrlInput = z.output<typeof CustomFieldDefinitionUrlInputSchema>;

export const CustomFieldDefinitionInputSchema = z.discriminatedUnion("fieldType", [CustomFieldDefinitionBooleanInputSchema, CustomFieldDefinitionDateInputSchema, CustomFieldDefinitionEmailInputSchema, CustomFieldDefinitionNumberInputSchema, CustomFieldDefinitionPhoneInputSchema, CustomFieldDefinitionSelectInputSchema, CustomFieldDefinitionTextInputSchema, CustomFieldDefinitionUrlInputSchema]);
export type CustomFieldDefinitionInput = z.output<typeof CustomFieldDefinitionInputSchema>;

export const CustomFieldsListRequestSchema = z
  .object({
    entityType: z.string(),
  })
  .readonly();
export type CustomFieldsListRequest = z.output<typeof CustomFieldsListRequestSchema>;

export const DashboardWidgetIdSchema = z.uuid().brand<"DashboardWidgetId">();
export type DashboardWidgetId = z.output<typeof DashboardWidgetIdSchema>;

export const DashboardWidgetBirthdaysSchema = z
  .object({
    type: z.literal("birthdays"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable(),
    window: BirthdayWindowSchema,
    limit: z.int32(),
  })
  .readonly();
export type DashboardWidgetBirthdays = z.output<typeof DashboardWidgetBirthdaysSchema>;

export const DashboardWidgetDebtorsSchema = z
  .object({
    type: z.literal("debtors"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable(),
    limit: z.int32(),
  })
  .readonly();
export type DashboardWidgetDebtors = z.output<typeof DashboardWidgetDebtorsSchema>;

export const DashboardWidgetSessionsSchema = z
  .object({
    type: z.literal("sessions"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable(),
  })
  .readonly();
export type DashboardWidgetSessions = z.output<typeof DashboardWidgetSessionsSchema>;

export const DashboardWidgetUnclosedSessionsSchema = z
  .object({
    type: z.literal("unclosedSessions"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable(),
    limit: z.int32(),
  })
  .readonly();
export type DashboardWidgetUnclosedSessions = z.output<typeof DashboardWidgetUnclosedSessionsSchema>;

export const DashboardWidgetSchema = z.discriminatedUnion("type", [DashboardWidgetBirthdaysSchema, DashboardWidgetDebtorsSchema, DashboardWidgetSessionsSchema, DashboardWidgetUnclosedSessionsSchema]);
export type DashboardWidget = z.output<typeof DashboardWidgetSchema>;

export const DashboardSettingsSchema = z
  .object({
    widgets: z.array(DashboardWidgetSchema).readonly(),
    layout: z.array(DashboardWidgetIdSchema).readonly(),
  })
  .readonly();
export type DashboardSettings = z.output<typeof DashboardSettingsSchema>;

export const DashboardWidgetBirthdaysInputSchema = z
  .object({
    type: z.literal("birthdays"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable().optional(),
    window: BirthdayWindowSchema.optional(),
    limit: z.int32().optional(),
  })
  .readonly();
export type DashboardWidgetBirthdaysInput = z.output<typeof DashboardWidgetBirthdaysInputSchema>;

export const DashboardWidgetDebtorsInputSchema = z
  .object({
    type: z.literal("debtors"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable().optional(),
    limit: z.int32().optional(),
  })
  .readonly();
export type DashboardWidgetDebtorsInput = z.output<typeof DashboardWidgetDebtorsInputSchema>;

export const DashboardWidgetSessionsInputSchema = z
  .object({
    type: z.literal("sessions"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable().optional(),
  })
  .readonly();
export type DashboardWidgetSessionsInput = z.output<typeof DashboardWidgetSessionsInputSchema>;

export const DashboardWidgetUnclosedSessionsInputSchema = z
  .object({
    type: z.literal("unclosedSessions"),
    id: DashboardWidgetIdSchema,
    title: z.string().nullable().optional(),
    limit: z.int32().optional(),
  })
  .readonly();
export type DashboardWidgetUnclosedSessionsInput = z.output<typeof DashboardWidgetUnclosedSessionsInputSchema>;

export const DashboardWidgetInputSchema = z.discriminatedUnion("type", [DashboardWidgetBirthdaysInputSchema, DashboardWidgetDebtorsInputSchema, DashboardWidgetSessionsInputSchema, DashboardWidgetUnclosedSessionsInputSchema]);
export type DashboardWidgetInput = z.output<typeof DashboardWidgetInputSchema>;

export const DashboardSettingsInputSchema = z
  .object({
    widgets: z.array(DashboardWidgetInputSchema).readonly().optional(),
    layout: z.array(DashboardWidgetIdSchema).readonly().optional(),
  })
  .readonly();
export type DashboardSettingsInput = z.output<typeof DashboardSettingsInputSchema>;

export const DayOfWeekSchema = z.enum(["MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY", "SUNDAY"]);
export type DayOfWeek = z.output<typeof DayOfWeekSchema>;

export const DebitFreezeSchemaSchema = z
  .object({
    endDate: LocalDateSchema,
    reason: z.string(),
  })
  .readonly();
export type DebitFreezeSchema = z.output<typeof DebitFreezeSchemaSchema>;

export const DebitMembershipSchemaSchema = z
  .object({
    id: MembershipIdSchema,
    name: z.string(),
    sessionsRemaining: z.int32().nullable(),
    sessionsTotal: z.int32().nullable(),
  })
  .readonly();
export type DebitMembershipSchema = z.output<typeof DebitMembershipSchemaSchema>;

export const DeleteBranchRequestSchema = z
  .object({
    ids: z.array(BranchIdSchema).readonly(),
  })
  .readonly();
export type DeleteBranchRequest = z.output<typeof DeleteBranchRequestSchema>;

export const DeleteChannelIntegrationRequestSchema = z
  .object({
    id: ChannelIntegrationIdSchema,
  })
  .readonly();
export type DeleteChannelIntegrationRequest = z.output<typeof DeleteChannelIntegrationRequestSchema>;

export const DeleteClientDocRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    docId: ClientDocIdSchema,
  })
  .readonly();
export type DeleteClientDocRequest = z.output<typeof DeleteClientDocRequestSchema>;

export const DeleteClientNoteRequestSchema = z
  .object({
    noteId: ClientNoteIdSchema,
  })
  .readonly();
export type DeleteClientNoteRequest = z.output<typeof DeleteClientNoteRequestSchema>;

export const DeleteDisciplineRequestSchema = z
  .object({
    ids: z.array(DisciplineIdSchema).readonly(),
  })
  .readonly();
export type DeleteDisciplineRequest = z.output<typeof DeleteDisciplineRequestSchema>;

export const DeleteHallRequestSchema = z
  .object({
    ids: z.array(HallIdSchema).readonly(),
  })
  .readonly();
export type DeleteHallRequest = z.output<typeof DeleteHallRequestSchema>;

export const DeleteLeadSourceRequestSchema = z
  .object({
    ids: z.array(LeadSourceIdSchema).readonly(),
  })
  .readonly();
export type DeleteLeadSourceRequest = z.output<typeof DeleteLeadSourceRequestSchema>;

export const DetachTaskUploadRequestSchema = z
  .object({
    taskId: TaskIdSchema,
    uploadId: UploadIdSchema,
  })
  .readonly();
export type DetachTaskUploadRequest = z.output<typeof DetachTaskUploadRequestSchema>;

export const DevicePlatformSchema = z.enum(["MACOS", "WINDOWS", "LINUX", "IOS", "ANDROID", "OTHER"]);
export type DevicePlatform = z.output<typeof DevicePlatformSchema>;

export const DisciplineDetailResponseSchema = z
  .object({
    id: DisciplineIdSchema,
    name: z.string(),
  })
  .readonly();
export type DisciplineDetailResponse = z.output<typeof DisciplineDetailResponseSchema>;

export const DisciplineListResponseSchema = z
  .object({
    disciplines: z.array(DisciplineDetailResponseSchema).readonly(),
  })
  .readonly();
export type DisciplineListResponse = z.output<typeof DisciplineListResponseSchema>;

export const EmployeesDisplaySettingsSchema = z
  .object({
    columns: z.array(z.string()).readonly(),
    sort: SortStateSchemaSchema.nullable(),
    savedViews: z.array(SavedViewSchemaSchema).readonly(),
  })
  .readonly();
export type EmployeesDisplaySettings = z.output<typeof EmployeesDisplaySettingsSchema>;

export const GroupsDisplaySettingsSchema = z
  .object({
    columns: z.array(z.string()).readonly(),
    sort: SortStateSchemaSchema.nullable(),
    savedViews: z.array(SavedViewSchemaSchema).readonly(),
  })
  .readonly();
export type GroupsDisplaySettings = z.output<typeof GroupsDisplaySettingsSchema>;

export const TasksDisplaySettingsSchema = z
  .object({
    columns: z.array(z.string()).readonly(),
    sort: SortStateSchemaSchema.nullable(),
    savedViews: z.array(SavedViewSchemaSchema).readonly(),
  })
  .readonly();
export type TasksDisplaySettings = z.output<typeof TasksDisplaySettingsSchema>;

export const DisplaySettingsSchema = z
  .object({
    clients: ClientsDisplaySettingsSchema,
    groups: GroupsDisplaySettingsSchema,
    employees: EmployeesDisplaySettingsSchema,
    tasks: TasksDisplaySettingsSchema,
    dashboard: DashboardSettingsSchema,
  })
  .readonly();
export type DisplaySettings = z.output<typeof DisplaySettingsSchema>;

export const EmployeesDisplaySettingsInputSchema = z
  .object({
    columns: z.array(z.string()).readonly().optional(),
    sort: SortStateSchemaSchema.nullable().optional(),
    savedViews: z.array(SavedViewSchemaInputSchema).readonly().optional(),
  })
  .readonly();
export type EmployeesDisplaySettingsInput = z.output<typeof EmployeesDisplaySettingsInputSchema>;

export const GroupsDisplaySettingsInputSchema = z
  .object({
    columns: z.array(z.string()).readonly().optional(),
    sort: SortStateSchemaSchema.nullable().optional(),
    savedViews: z.array(SavedViewSchemaInputSchema).readonly().optional(),
  })
  .readonly();
export type GroupsDisplaySettingsInput = z.output<typeof GroupsDisplaySettingsInputSchema>;

export const TasksDisplaySettingsInputSchema = z
  .object({
    columns: z.array(z.string()).readonly().optional(),
    sort: SortStateSchemaSchema.nullable().optional(),
    savedViews: z.array(SavedViewSchemaInputSchema).readonly().optional(),
  })
  .readonly();
export type TasksDisplaySettingsInput = z.output<typeof TasksDisplaySettingsInputSchema>;

export const DisplaySettingsInputSchema = z
  .object({
    clients: ClientsDisplaySettingsInputSchema.optional(),
    groups: GroupsDisplaySettingsInputSchema.optional(),
    employees: EmployeesDisplaySettingsInputSchema.optional(),
    tasks: TasksDisplaySettingsInputSchema.optional(),
    dashboard: DashboardSettingsInputSchema.optional(),
  })
  .readonly();
export type DisplaySettingsInput = z.output<typeof DisplaySettingsInputSchema>;

export const EditClientNoteRequestSchema = z
  .object({
    noteId: ClientNoteIdSchema,
    text: z.string().max(2000),
  })
  .readonly();
export type EditClientNoteRequest = z.output<typeof EditClientNoteRequestSchema>;

export const EditClientRequestSchema = z
  .object({
    id: ClientIdSchema,
    name: z.string().trim().min(1),
    avatarId: UploadIdSchema.nullable().optional(),
    birthday: LocalDateSchema.nullable().optional(),
    gender: GenderSchema,
    leadSourceId: LeadSourceIdSchema.nullable().optional(),
    customFields: z.array(CustomFieldValueSchema).readonly().optional(),
    contacts: z.array(ClientContactInputInputSchema).readonly().optional(),
  })
  .readonly();
export type EditClientRequest = z.output<typeof EditClientRequestSchema>;

export const EditGroupRequestSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string().trim().min(1),
    disciplineIds: z.array(DisciplineIdSchema).readonly().optional(),
    employeeIds: z.array(EmployeeIdSchema).readonly().optional(),
    shownInWidgets: z.boolean(),
  })
  .readonly();
export type EditGroupRequest = z.output<typeof EditGroupRequestSchema>;

export const EditScheduleWidgetRequestSchema = z
  .object({
    id: ScheduleWidgetIdSchema,
    name: z.string().trim().min(1),
    enabled: z.boolean(),
    horizon: z.int32().min(7).max(90),
    showCoaches: z.boolean(),
    showHall: z.boolean(),
    showDisciplines: z.boolean(),
    excludedGroupIds: z.array(GroupIdSchema).readonly(),
  })
  .readonly();
export type EditScheduleWidgetRequest = z.output<typeof EditScheduleWidgetRequestSchema>;

export const EmployeeAccessStatusSchema = z.enum(["NO_ACCESS", "INVITED", "ACTIVE", "BLOCKED"]);
export type EmployeeAccessStatus = z.output<typeof EmployeeAccessStatusSchema>;

export const EmployeeDetailRequestSchema = z
  .object({
    id: EmployeeIdSchema,
  })
  .readonly();
export type EmployeeDetailRequest = z.output<typeof EmployeeDetailRequestSchema>;

export const EmployeeRoleSchema = z
  .object({
    id: z.uuid(),
    name: z.string(),
  })
  .readonly();
export type EmployeeRole = z.output<typeof EmployeeRoleSchema>;

export const EmployeeDetailResponseSchema = z
  .object({
    id: EmployeeIdSchema,
    name: z.string(),
    avatarId: UploadIdSchema.nullable(),
    isOwner: z.boolean(),
    status: EmployeeAccessStatusSchema,
    lastSeenAt: InstantSchema.nullable(),
    online: z.boolean(),
    joinedAt: InstantSchema,
    roles: z.array(EmployeeRoleSchema).readonly(),
    phoneNo: z.string().nullable(),
    email: z.string().nullable(),
    grantedPermissions: z.array(UserPermissionSchema).readonly(),
    revokedPermissions: z.array(UserPermissionSchema).readonly(),
    allBranchesAccess: z.boolean(),
    branchIds: z.array(BranchIdSchema).readonly(),
  })
  .readonly();
export type EmployeeDetailResponse = z.output<typeof EmployeeDetailResponseSchema>;

export const EmployeeListItemSchema = z
  .object({
    id: EmployeeIdSchema,
    name: z.string(),
    avatarId: UploadIdSchema.nullable(),
    isOwner: z.boolean(),
    status: EmployeeAccessStatusSchema,
    lastSeenAt: InstantSchema.nullable(),
    online: z.boolean(),
    joinedAt: InstantSchema,
    roles: z.array(EmployeeRoleSchema).readonly(),
    phoneNo: z.string().nullable(),
    email: z.string().nullable(),
  })
  .readonly();
export type EmployeeListItem = z.output<typeof EmployeeListItemSchema>;

export const EmployeeListResponseSchema = z
  .object({
    employees: z.array(EmployeeListItemSchema).readonly(),
    total: z.int32(),
  })
  .readonly();
export type EmployeeListResponse = z.output<typeof EmployeeListResponseSchema>;

export const EmployeeSessionsRequestSchema = z
  .object({
    employeeId: EmployeeIdSchema,
  })
  .readonly();
export type EmployeeSessionsRequest = z.output<typeof EmployeeSessionsRequestSchema>;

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

export const ExportFormatSchema = z.enum(["csv", "xlsx"]);
export type ExportFormat = z.output<typeof ExportFormatSchema>;

export const ExtendMembershipRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
    endDate: LocalDateSchema,
    reason: z.string(),
  })
  .readonly();
export type ExtendMembershipRequest = z.output<typeof ExtendMembershipRequestSchema>;

export const ForgotPasswordRequestSchema = z
  .object({
    email: z.string(),
  })
  .readonly();
export type ForgotPasswordRequest = z.output<typeof ForgotPasswordRequestSchema>;

export const FreezeMembershipRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    reason: z.string(),
  })
  .readonly();
export type FreezeMembershipRequest = z.output<typeof FreezeMembershipRequestSchema>;

export const FreezeStatusSchema = z.enum(["SCHEDULED", "ACTIVE"]);
export type FreezeStatus = z.output<typeof FreezeStatusSchema>;

export const GroupAttendanceRequestSchema = z
  .object({
    groupId: GroupIdSchema,
    from: LocalDateSchema,
    to: LocalDateSchema,
  })
  .readonly();
export type GroupAttendanceRequest = z.output<typeof GroupAttendanceRequestSchema>;

export const GroupAttendanceRowSchemaSchema = z
  .object({
    clientId: ClientIdSchema,
    name: z.string(),
    presentCount: z.int32(),
    absentCount: z.int32(),
    marks: z.array(AttendanceMarkSchemaSchema).readonly(),
  })
  .readonly();
export type GroupAttendanceRowSchema = z.output<typeof GroupAttendanceRowSchemaSchema>;

export const GroupAttendanceResponseSchema = z
  .object({
    sessions: z.array(AttendanceSessionSchemaSchema).readonly(),
    participants: z.array(GroupAttendanceRowSchemaSchema).readonly(),
  })
  .readonly();
export type GroupAttendanceResponse = z.output<typeof GroupAttendanceResponseSchema>;

export const GroupClientAttentionSchema = z.enum(["DEBT", "NO_MEMBERSHIP", "MEMBERSHIP_ENDING"]);
export type GroupClientAttention = z.output<typeof GroupClientAttentionSchema>;

export const GroupCreateRequestSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string().trim().min(1),
    disciplineIds: z.array(DisciplineIdSchema).readonly().optional(),
    employeeIds: z.array(EmployeeIdSchema).readonly().optional(),
    shownInWidgets: z.boolean().optional(),
  })
  .readonly();
export type GroupCreateRequest = z.output<typeof GroupCreateRequestSchema>;

export const GroupDetailRequestSchema = z
  .object({
    id: GroupIdSchema,
  })
  .readonly();
export type GroupDetailRequest = z.output<typeof GroupDetailRequestSchema>;

export const GroupDisciplineSchema = z
  .object({
    id: DisciplineIdSchema,
    name: z.string(),
  })
  .readonly();
export type GroupDiscipline = z.output<typeof GroupDisciplineSchema>;

export const GroupEmployeeSchema = z
  .object({
    id: EmployeeIdSchema,
    name: z.string(),
    avatarId: UploadIdSchema.nullable(),
  })
  .readonly();
export type GroupEmployee = z.output<typeof GroupEmployeeSchema>;

export const ValiditySchema = z
  .object({
    from: LocalDateSchema,
    to: LocalDateSchema.nullable(),
  })
  .readonly();
export type Validity = z.output<typeof ValiditySchema>;

export const ScheduleSlotSchema = z
  .object({
    dayOfWeek: DayOfWeekSchema,
    startAt: LocalTimeSchema,
    endAt: LocalTimeSchema,
    hallId: HallIdSchema,
    hallName: z.string().nullable(),
    validity: ValiditySchema.nullable(),
  })
  .readonly();
export type ScheduleSlot = z.output<typeof ScheduleSlotSchema>;

export const GroupDetailResponseSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string(),
    schedule: z.array(ScheduleSlotSchema).readonly(),
    scheduleChangeAt: LocalDateSchema.nullable(),
    disciplines: z.array(GroupDisciplineSchema).readonly(),
    employees: z.array(GroupEmployeeSchema).readonly(),
    shownInWidgets: z.boolean(),
  })
  .readonly();
export type GroupDetailResponse = z.output<typeof GroupDetailResponseSchema>;

export const GroupListItemSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string(),
    schedule: z.array(ScheduleSlotSchema).readonly(),
    scheduleChangeAt: LocalDateSchema.nullable(),
    employees: z.array(GroupEmployeeSchema).readonly(),
  })
  .readonly();
export type GroupListItem = z.output<typeof GroupListItemSchema>;

export const GroupListRequestSchema = z
  .object({
    name: z.string().nullable().optional(),
    disciplineIds: z.array(DisciplineIdSchema).readonly().optional(),
    employeeIds: z.array(EmployeeIdSchema).readonly().optional(),
  })
  .readonly();
export type GroupListRequest = z.output<typeof GroupListRequestSchema>;

export const GroupListResponseSchema = z
  .object({
    groups: z.array(GroupListItemSchema).readonly(),
    total: z.int32(),
  })
  .readonly();
export type GroupListResponse = z.output<typeof GroupListResponseSchema>;

export const GroupRosterMembershipSchema = z
  .object({
    id: MembershipIdSchema,
    name: z.string(),
    activated: z.boolean(),
    sessionsTotal: z.int32().nullable(),
    sessionsRemaining: z.int32().nullable(),
    endDate: LocalDateSchema.nullable(),
    endingSoon: z.array(EndingSoonReasonSchema).readonly(),
    closePending: z.boolean(),
  })
  .readonly();
export type GroupRosterMembership = z.output<typeof GroupRosterMembershipSchema>;

export const GroupRosterClientSchema = z
  .object({
    id: ClientIdSchema,
    name: z.string(),
    avatarId: UploadIdSchema.nullable(),
    membership: GroupRosterMembershipSchema.nullable(),
    hasNextMembership: z.boolean(),
    unpaidSessions: z.int32(),
    canRepay: z.boolean(),
    balance: MoneySchema,
    attention: GroupClientAttentionSchema.nullable(),
  })
  .readonly();
export type GroupRosterClient = z.output<typeof GroupRosterClientSchema>;

export const GroupRosterRequestSchema = z
  .object({
    groupId: GroupIdSchema,
  })
  .readonly();
export type GroupRosterRequest = z.output<typeof GroupRosterRequestSchema>;

export const GroupRosterResponseSchema = z
  .object({
    clients: z.array(GroupRosterClientSchema).readonly(),
  })
  .readonly();
export type GroupRosterResponse = z.output<typeof GroupRosterResponseSchema>;

export const GroupSelectItemSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string(),
  })
  .readonly();
export type GroupSelectItem = z.output<typeof GroupSelectItemSchema>;

export const GroupSessionAttendanceSchemaSchema = z
  .object({
    present: z.int32(),
    total: z.int32(),
  })
  .readonly();
export type GroupSessionAttendanceSchema = z.output<typeof GroupSessionAttendanceSchemaSchema>;

export const ScheduleCoachSchemaSchema = z
  .object({
    id: EmployeeIdSchema,
    name: z.string(),
  })
  .readonly();
export type ScheduleCoachSchema = z.output<typeof ScheduleCoachSchemaSchema>;

export const ScheduleHallSchemaSchema = z
  .object({
    id: HallIdSchema,
    name: z.string(),
  })
  .readonly();
export type ScheduleHallSchema = z.output<typeof ScheduleHallSchemaSchema>;

export const SessionStatusSchema = z.enum(["SCHEDULED", "COMPLETED", "CANCELLED"]);
export type SessionStatus = z.output<typeof SessionStatusSchema>;

export const GroupSessionSchemaSchema = z
  .object({
    id: SessionIdSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hall: ScheduleHallSchemaSchema,
    coaches: z.array(ScheduleCoachSchemaSchema).readonly(),
    coachesOverridden: z.boolean(),
    status: SessionStatusSchema,
    rescheduledFrom: LocalDateSchema.nullable(),
    isManual: z.boolean(),
    attendance: GroupSessionAttendanceSchemaSchema.nullable(),
  })
  .readonly();
export type GroupSessionSchema = z.output<typeof GroupSessionSchemaSchema>;

export const GroupSessionsRequestSchema = z
  .object({
    groupId: GroupIdSchema,
    from: LocalDateSchema,
    to: LocalDateSchema,
  })
  .readonly();
export type GroupSessionsRequest = z.output<typeof GroupSessionsRequestSchema>;

export const GroupSessionsResponseSchema = z
  .object({
    sessions: z.array(GroupSessionSchemaSchema).readonly(),
    last: GroupSessionSchemaSchema.nullable(),
    next: GroupSessionSchemaSchema.nullable(),
  })
  .readonly();
export type GroupSessionsResponse = z.output<typeof GroupSessionsResponseSchema>;

export const HallDetailResponseSchema = z
  .object({
    id: HallIdSchema,
    name: z.string(),
  })
  .readonly();
export type HallDetailResponse = z.output<typeof HallDetailResponseSchema>;

export const HallListResponseSchema = z
  .object({
    halls: z.array(HallDetailResponseSchema).readonly(),
  })
  .readonly();
export type HallListResponse = z.output<typeof HallListResponseSchema>;

export const InboundReceiptIdSchema = z.uuid().brand<"InboundReceiptId">();
export type InboundReceiptId = z.output<typeof InboundReceiptIdSchema>;

export const InboxCounterResponseSchema = z
  .object({
    count: z.int32(),
  })
  .readonly();
export type InboxCounterResponse = z.output<typeof InboxCounterResponseSchema>;

export const InboxFilterSchemaSchema = z.enum(["ALL", "UNREAD", "UNRESOLVED"]);
export type InboxFilterSchema = z.output<typeof InboxFilterSchemaSchema>;

export const InboxMessageDirectionSchemaSchema = z.enum(["INBOUND", "OUTBOUND"]);
export type InboxMessageDirectionSchema = z.output<typeof InboxMessageDirectionSchemaSchema>;

export const InboxItemSchemaClientSchema = z
  .object({
    type: z.literal("client"),
    clientId: ClientIdSchema,
    clientName: z.string(),
    lastMessageBody: z.string(),
    lastMessageAt: z.string(),
    lastMessageDirection: InboxMessageDirectionSchemaSchema,
    unreadCount: z.int32(),
  })
  .readonly();
export type InboxItemSchemaClient = z.output<typeof InboxItemSchemaClientSchema>;

export const InboxItemSchemaUnresolvedSchema = z
  .object({
    type: z.literal("unresolved"),
    integrationId: ChannelIntegrationIdSchema,
    channelName: z.string(),
    address: z.string(),
    displayName: z.string(),
    username: z.string().nullable(),
    phone: z.string().nullable(),
    unresolvedCount: z.int32(),
    lastMessageBody: z.string(),
    lastMessageAt: z.string(),
  })
  .readonly();
export type InboxItemSchemaUnresolved = z.output<typeof InboxItemSchemaUnresolvedSchema>;

export const InboxItemSchemaSchema = z.discriminatedUnion("type", [InboxItemSchemaClientSchema, InboxItemSchemaUnresolvedSchema]);
export type InboxItemSchema = z.output<typeof InboxItemSchemaSchema>;

export const InboxListRequestSchema = z
  .object({
    filter: InboxFilterSchemaSchema.optional(),
    limit: z.int32().optional(),
    offset: z.int32().optional(),
  })
  .readonly();
export type InboxListRequest = z.output<typeof InboxListRequestSchema>;

export const InboxListResponseSchema = z
  .object({
    items: z.array(InboxItemSchemaSchema).readonly(),
    total: z.int32(),
  })
  .readonly();
export type InboxListResponse = z.output<typeof InboxListResponseSchema>;

export const InitiatePaymentRequestSchema = z
  .object({
    amount: z.int(),
    description: z.string(),
  })
  .readonly();
export type InitiatePaymentRequest = z.output<typeof InitiatePaymentRequestSchema>;

export const IssueMembershipRequestSchema = z
  .object({
    id: MembershipIdSchema,
    clientId: ClientIdSchema,
    tariffPlanId: TariffPlanIdSchema.nullable(),
    name: z.string(),
    sessions: z.int32().positive().nullable(),
    groupIds: z.array(GroupIdSchema).readonly(),
    durationValue: z.int32().positive(),
    durationUnit: DurationUnitSchema,
    price: MoneySchema,
    activationMode: ActivationModeSchema,
    activateOn: LocalDateSchema.nullable().optional(),
    activationDeadline: LocalDateSchema.nullable().optional(),
    closeMode: CloseModeSchema,
    payment: PaymentInputSchema.nullable().optional(),
  })
  .readonly();
export type IssueMembershipRequest = z.output<typeof IssueMembershipRequestSchema>;

export const JournalAbsenceNoticeSchemaSchema = z
  .object({
    phone: z.string(),
    createdAt: InstantSchema,
  })
  .readonly();
export type JournalAbsenceNoticeSchema = z.output<typeof JournalAbsenceNoticeSchemaSchema>;

export const JournalParticipantRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
    clientId: ClientIdSchema,
  })
  .readonly();
export type JournalParticipantRequest = z.output<typeof JournalParticipantRequestSchema>;

export const ParticipationKindSchema = z.enum(["REGULAR", "ONE_TIME"]);
export type ParticipationKind = z.output<typeof ParticipationKindSchema>;

export const JournalParticipantSchemaSchema = z
  .object({
    clientId: ClientIdSchema,
    name: z.string(),
    kind: ParticipationKindSchema,
    presence: AttendancePresenceSchema.nullable(),
    labels: z.array(AttendanceLabelSchemaSchema).readonly(),
    absenceNotice: JournalAbsenceNoticeSchemaSchema.nullable(),
  })
  .readonly();
export type JournalParticipantSchema = z.output<typeof JournalParticipantSchemaSchema>;

export const LeadSourceDetailResponseSchema = z
  .object({
    id: LeadSourceIdSchema,
    name: z.string(),
    description: z.string(),
  })
  .readonly();
export type LeadSourceDetailResponse = z.output<typeof LeadSourceDetailResponseSchema>;

export const LeadSourceListResponseSchema = z
  .object({
    leadSources: z.array(LeadSourceDetailResponseSchema).readonly(),
  })
  .readonly();
export type LeadSourceListResponse = z.output<typeof LeadSourceListResponseSchema>;

export const LoginRequestSchema = z
  .object({
    username: z.string(),
    password: z.string(),
    branchId: BranchIdSchema,
  })
  .readonly();
export type LoginRequest = z.output<typeof LoginRequestSchema>;

export const LoginResponseSchema = z
  .object({
    accessToken: z.string(),
    refreshToken: z.string(),
  })
  .readonly();
export type LoginResponse = z.output<typeof LoginResponseSchema>;

export const MarkAttendanceRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
    clientId: ClientIdSchema,
    presence: AttendancePresenceSchema.nullable(),
    labelIds: z.array(AttendanceLabelIdSchema).readonly().optional(),
  })
  .readonly();
export type MarkAttendanceRequest = z.output<typeof MarkAttendanceRequestSchema>;

export const MarkConversationReadRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    upTo: z.string(),
  })
  .readonly();
export type MarkConversationReadRequest = z.output<typeof MarkConversationReadRequestSchema>;

export const MarkNotificationsReadRequestSchema = z
  .object({
    ids: z.array(z.uuid()).readonly(),
  })
  .readonly();
export type MarkNotificationsReadRequest = z.output<typeof MarkNotificationsReadRequestSchema>;

export const MarkRemainingAbsentRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
    labelId: AttendanceLabelIdSchema,
  })
  .readonly();
export type MarkRemainingAbsentRequest = z.output<typeof MarkRemainingAbsentRequestSchema>;

export const MedicalCertificateClientRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type MedicalCertificateClientRequest = z.output<typeof MedicalCertificateClientRequestSchema>;

export const MedicalCertificateSettingsResponseSchema = z
  .object({
    enabled: z.boolean(),
  })
  .readonly();
export type MedicalCertificateSettingsResponse = z.output<typeof MedicalCertificateSettingsResponseSchema>;

export const MembershipEventSchemaActivatedSchema = z
  .object({
    type: z.literal("activated"),
    reason: ActivationReasonSchema,
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
  })
  .readonly();
export type MembershipEventSchemaActivated = z.output<typeof MembershipEventSchemaActivatedSchema>;

export const MembershipEventSchemaCloseNotifiedSchema = z
  .object({
    type: z.literal("close_notified"),
  })
  .readonly();
export type MembershipEventSchemaCloseNotified = z.output<typeof MembershipEventSchemaCloseNotifiedSchema>;

export const MembershipEventSchemaClosedSchema = z
  .object({
    type: z.literal("closed"),
    reason: CloseReasonSchema,
    closedOn: LocalDateSchema,
  })
  .readonly();
export type MembershipEventSchemaClosed = z.output<typeof MembershipEventSchemaClosedSchema>;

export const MembershipEventSchemaDebitReversedSchema = z
  .object({
    type: z.literal("debit_reversed"),
    sessionId: SessionIdSchema,
    sessionDate: LocalDateSchema,
  })
  .readonly();
export type MembershipEventSchemaDebitReversed = z.output<typeof MembershipEventSchemaDebitReversedSchema>;

export const MembershipEventSchemaDebitedSchema = z
  .object({
    type: z.literal("debited"),
    sessionId: SessionIdSchema,
    sessionDate: LocalDateSchema,
    debtRepayment: z.boolean(),
  })
  .readonly();
export type MembershipEventSchemaDebited = z.output<typeof MembershipEventSchemaDebitedSchema>;

export const MembershipEventSchemaExtendedSchema = z
  .object({
    type: z.literal("extended"),
    previousEndDate: LocalDateSchema,
    endDate: LocalDateSchema,
    reason: z.string(),
  })
  .readonly();
export type MembershipEventSchemaExtended = z.output<typeof MembershipEventSchemaExtendedSchema>;

export const MembershipEventSchemaFrozenSchema = z
  .object({
    type: z.literal("frozen"),
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    reason: z.string(),
    membershipEndDate: LocalDateSchema,
  })
  .readonly();
export type MembershipEventSchemaFrozen = z.output<typeof MembershipEventSchemaFrozenSchema>;

export const MembershipEventSchemaIssuedSchema = z
  .object({
    type: z.literal("issued"),
    activationMode: ActivationModeSchema,
    activateOn: LocalDateSchema.nullable(),
    activationDeadline: LocalDateSchema.nullable(),
    closeMode: CloseModeSchema,
  })
  .readonly();
export type MembershipEventSchemaIssued = z.output<typeof MembershipEventSchemaIssuedSchema>;

export const MembershipEventSchemaRevokedSchema = z
  .object({
    type: z.literal("revoked"),
  })
  .readonly();
export type MembershipEventSchemaRevoked = z.output<typeof MembershipEventSchemaRevokedSchema>;

export const UnfreezeReasonSchema = z.enum(["CANCELLED", "MANUAL", "VISIT", "EXPIRED"]);
export type UnfreezeReason = z.output<typeof UnfreezeReasonSchema>;

export const MembershipEventSchemaUnfrozenSchema = z
  .object({
    type: z.literal("unfrozen"),
    reason: UnfreezeReasonSchema,
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    membershipEndDate: LocalDateSchema,
  })
  .readonly();
export type MembershipEventSchemaUnfrozen = z.output<typeof MembershipEventSchemaUnfrozenSchema>;

export const MembershipEventSchemaSchema = z.discriminatedUnion("type", [MembershipEventSchemaActivatedSchema, MembershipEventSchemaCloseNotifiedSchema, MembershipEventSchemaClosedSchema, MembershipEventSchemaDebitReversedSchema, MembershipEventSchemaDebitedSchema, MembershipEventSchemaExtendedSchema, MembershipEventSchemaFrozenSchema, MembershipEventSchemaIssuedSchema, MembershipEventSchemaRevokedSchema, MembershipEventSchemaUnfrozenSchema]);
export type MembershipEventSchema = z.output<typeof MembershipEventSchemaSchema>;

export const MembershipFreezeSchemaSchema = z
  .object({
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    reason: z.string(),
    frozenBy: EmployeeIdSchema.nullable(),
    status: FreezeStatusSchema,
  })
  .readonly();
export type MembershipFreezeSchema = z.output<typeof MembershipFreezeSchemaSchema>;

export const MembershipGroupSchemaSchema = z
  .object({
    id: GroupIdSchema,
    name: z.string(),
  })
  .readonly();
export type MembershipGroupSchema = z.output<typeof MembershipGroupSchemaSchema>;

export const MembershipHistoryEntrySchemaSchema = z
  .object({
    id: z.uuid(),
    occurredAt: InstantSchema,
    actorId: EmployeeIdSchema.nullable(),
    actorName: z.string().nullable(),
    event: MembershipEventSchemaSchema,
  })
  .readonly();
export type MembershipHistoryEntrySchema = z.output<typeof MembershipHistoryEntrySchemaSchema>;

export const MembershipHistoryRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
  })
  .readonly();
export type MembershipHistoryRequest = z.output<typeof MembershipHistoryRequestSchema>;

export const MembershipHistoryResponseSchema = z
  .object({
    entries: z.array(MembershipHistoryEntrySchemaSchema).readonly(),
  })
  .readonly();
export type MembershipHistoryResponse = z.output<typeof MembershipHistoryResponseSchema>;

export const MembershipListRequestSchema = z
  .object({
    clientId: ClientIdSchema,
  })
  .readonly();
export type MembershipListRequest = z.output<typeof MembershipListRequestSchema>;

export const SalePaymentStateSchema = z.enum(["UNPAID", "PARTIAL", "PAID"]);
export type SalePaymentState = z.output<typeof SalePaymentStateSchema>;

export const MembershipSaleSchemaSchema = z
  .object({
    saleId: SaleIdSchema,
    paid: MoneySchema,
    debt: MoneySchema,
    paymentState: SalePaymentStateSchema,
  })
  .readonly();
export type MembershipSaleSchema = z.output<typeof MembershipSaleSchemaSchema>;

export const MembershipStateSchemaActiveSchema = z
  .object({
    type: z.literal("active"),
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    termPosition: TermPositionSchema,
    endingSoon: z.array(EndingSoonReasonSchema).readonly(),
    closePending: z.boolean(),
    freeze: MembershipFreezeSchemaSchema.nullable(),
  })
  .readonly();
export type MembershipStateSchemaActive = z.output<typeof MembershipStateSchemaActiveSchema>;

export const MembershipStateSchemaClosedSchema = z
  .object({
    type: z.literal("closed"),
    startDate: LocalDateSchema,
    endDate: LocalDateSchema,
    closedOn: LocalDateSchema,
    reason: CloseReasonSchema,
  })
  .readonly();
export type MembershipStateSchemaClosed = z.output<typeof MembershipStateSchemaClosedSchema>;

export const MembershipStateSchemaInactiveSchema = z
  .object({
    type: z.literal("inactive"),
    activateOn: LocalDateSchema.nullable(),
  })
  .readonly();
export type MembershipStateSchemaInactive = z.output<typeof MembershipStateSchemaInactiveSchema>;

export const MembershipStateSchemaRevokedSchema = z
  .object({
    type: z.literal("revoked"),
    startDate: LocalDateSchema.nullable(),
    endDate: LocalDateSchema.nullable(),
  })
  .readonly();
export type MembershipStateSchemaRevoked = z.output<typeof MembershipStateSchemaRevokedSchema>;

export const MembershipStateSchemaSchema = z.discriminatedUnion("type", [MembershipStateSchemaActiveSchema, MembershipStateSchemaClosedSchema, MembershipStateSchemaInactiveSchema, MembershipStateSchemaRevokedSchema]);
export type MembershipStateSchema = z.output<typeof MembershipStateSchemaSchema>;

export const MembershipSchemaSchema = z
  .object({
    id: MembershipIdSchema,
    name: z.string(),
    tariffPlanId: TariffPlanIdSchema.nullable(),
    sessionsTotal: z.int32().nullable(),
    sessionsRemaining: z.int32().nullable(),
    durationValue: z.int32(),
    durationUnit: DurationUnitSchema,
    price: MoneySchema,
    activationMode: ActivationModeSchema,
    activationDeadline: LocalDateSchema.nullable(),
    closeMode: CloseModeSchema,
    issuedOn: LocalDateSchema,
    groups: z.array(MembershipGroupSchemaSchema).readonly(),
    state: MembershipStateSchemaSchema,
    sale: MembershipSaleSchemaSchema,
  })
  .readonly();
export type MembershipSchema = z.output<typeof MembershipSchemaSchema>;

export const MembershipListResponseSchema = z
  .object({
    memberships: z.array(MembershipSchemaSchema).readonly(),
  })
  .readonly();
export type MembershipListResponse = z.output<typeof MembershipListResponseSchema>;

export const NotificationSubjectSchemaClientSchema = z
  .object({
    type: z.literal("client"),
    id: ClientIdSchema,
  })
  .readonly();
export type NotificationSubjectSchemaClient = z.output<typeof NotificationSubjectSchemaClientSchema>;

export const NotificationSubjectSchemaGroupSchema = z
  .object({
    type: z.literal("group"),
    id: GroupIdSchema,
  })
  .readonly();
export type NotificationSubjectSchemaGroup = z.output<typeof NotificationSubjectSchemaGroupSchema>;

export const NotificationSubjectSchemaNoneSchema = z
  .object({
    type: z.literal("none"),
  })
  .readonly();
export type NotificationSubjectSchemaNone = z.output<typeof NotificationSubjectSchemaNoneSchema>;

export const NotificationSubjectSchemaSchema = z.discriminatedUnion("type", [NotificationSubjectSchemaClientSchema, NotificationSubjectSchemaGroupSchema, NotificationSubjectSchemaNoneSchema]);
export type NotificationSubjectSchema = z.output<typeof NotificationSubjectSchemaSchema>;

export const NotificationItemSchema = z
  .object({
    id: z.uuid(),
    title: z.string(),
    body: z.string(),
    subject: NotificationSubjectSchemaSchema,
    isRead: z.boolean(),
    createdAt: InstantSchema,
  })
  .readonly();
export type NotificationItem = z.output<typeof NotificationItemSchema>;

export const NotificationsRequestSchema = z
  .object({
    isRead: z.boolean().nullable().optional(),
  })
  .readonly();
export type NotificationsRequest = z.output<typeof NotificationsRequestSchema>;

export const NotificationsResponseSchema = z
  .object({
    notifications: z.array(NotificationItemSchema).readonly(),
    unreadCount: z.int32(),
  })
  .readonly();
export type NotificationsResponse = z.output<typeof NotificationsResponseSchema>;

export const OrgBalanceOperationTypeSchema = z.enum(["replenishment", "bonus", "system_fee", "admin_credit", "admin_debit"]);
export type OrgBalanceOperationType = z.output<typeof OrgBalanceOperationTypeSchema>;

export const OrgBalanceJournalEntrySchema = z
  .object({
    id: z.uuid(),
    amount: MoneySchema,
    balanceAfter: MoneySchema,
    operationType: OrgBalanceOperationTypeSchema,
    description: z.string(),
    createdAt: InstantSchema,
  })
  .readonly();
export type OrgBalanceJournalEntry = z.output<typeof OrgBalanceJournalEntrySchema>;

export const OrgBalanceDetailResponseSchema = z
  .object({
    totalAmount: MoneySchema,
    history: z.array(OrgBalanceJournalEntrySchema).readonly(),
  })
  .readonly();
export type OrgBalanceDetailResponse = z.output<typeof OrgBalanceDetailResponseSchema>;

export const OrgSettingsResponseSchema = z
  .object({
    name: z.string(),
    timezone: z.string(),
    currency: CurrencySchema,
  })
  .readonly();
export type OrgSettingsResponse = z.output<typeof OrgSettingsResponseSchema>;

export const ParticipantDebitStateSchemaDebitedSchema = z
  .object({
    type: z.literal("debited"),
    membership: DebitMembershipSchemaSchema,
  })
  .readonly();
export type ParticipantDebitStateSchemaDebited = z.output<typeof ParticipantDebitStateSchemaDebitedSchema>;

export const ParticipantDebitStateSchemaNoMembershipSchema = z
  .object({
    type: z.literal("no_membership"),
  })
  .readonly();
export type ParticipantDebitStateSchemaNoMembership = z.output<typeof ParticipantDebitStateSchemaNoMembershipSchema>;

export const ParticipantDebitStateSchemaNotDebitedSchema = z
  .object({
    type: z.literal("not_debited"),
  })
  .readonly();
export type ParticipantDebitStateSchemaNotDebited = z.output<typeof ParticipantDebitStateSchemaNotDebitedSchema>;

export const ParticipantDebitStateSchemaWillDebitSchema = z
  .object({
    type: z.literal("will_debit"),
    membership: DebitMembershipSchemaSchema,
    activates: z.boolean(),
    freeze: DebitFreezeSchemaSchema.nullable(),
  })
  .readonly();
export type ParticipantDebitStateSchemaWillDebit = z.output<typeof ParticipantDebitStateSchemaWillDebitSchema>;

export const ParticipantDebitStateSchemaSchema = z.discriminatedUnion("type", [ParticipantDebitStateSchemaDebitedSchema, ParticipantDebitStateSchemaNoMembershipSchema, ParticipantDebitStateSchemaNotDebitedSchema, ParticipantDebitStateSchemaWillDebitSchema]);
export type ParticipantDebitStateSchema = z.output<typeof ParticipantDebitStateSchemaSchema>;

export const ParticipantDebitSchemaSchema = z
  .object({
    clientId: ClientIdSchema,
    debit: ParticipantDebitStateSchemaSchema,
  })
  .readonly();
export type ParticipantDebitSchema = z.output<typeof ParticipantDebitSchemaSchema>;

export const PaySaleRequestSchema = z
  .object({
    saleId: SaleIdSchema,
    occurredOn: LocalDateSchema,
    payment: PaymentInputSchema,
    comment: z.string().nullable().optional(),
  })
  .readonly();
export type PaySaleRequest = z.output<typeof PaySaleRequestSchema>;

export const PaymentUrlResponseSchema = z
  .object({
    paymentId: z.uuid(),
    confirmationUrl: z.string(),
  })
  .readonly();
export type PaymentUrlResponse = z.output<typeof PaymentUrlResponseSchema>;

export const PayoutAdvanceRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    cashAccountId: CashAccountIdSchema,
    amount: MoneySchema,
    occurredOn: LocalDateSchema,
    comment: z.string().nullable().optional(),
  })
  .readonly();
export type PayoutAdvanceRequest = z.output<typeof PayoutAdvanceRequestSchema>;

export const PublicScheduleRequestSchema = z
  .object({
    key: z.string(),
    from: LocalDateSchema.nullable().optional(),
    to: LocalDateSchema.nullable().optional(),
  })
  .readonly();
export type PublicScheduleRequest = z.output<typeof PublicScheduleRequestSchema>;

export const PublicScheduleSessionSchemaSchema = z
  .object({
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    groupName: z.string(),
    hall: z.string().nullable(),
    disciplines: z.array(z.string()).readonly().nullable(),
    coaches: z.array(z.string()).readonly().nullable(),
    cancelled: z.boolean(),
  })
  .readonly();
export type PublicScheduleSessionSchema = z.output<typeof PublicScheduleSessionSchemaSchema>;

export const PublicScheduleResponseSchema = z
  .object({
    today: LocalDateSchema,
    periodStart: LocalDateSchema,
    periodEnd: LocalDateSchema,
    sessions: z.array(PublicScheduleSessionSchemaSchema).readonly(),
  })
  .readonly();
export type PublicScheduleResponse = z.output<typeof PublicScheduleResponseSchema>;

export const RemoveClientFromGroupRequestSchema = z
  .object({
    clientIds: z.array(ClientIdSchema).readonly(),
    groupId: GroupIdSchema,
  })
  .readonly();
export type RemoveClientFromGroupRequest = z.output<typeof RemoveClientFromGroupRequestSchema>;

export const RenameClientDocRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    docId: ClientDocIdSchema,
    name: z.string(),
  })
  .readonly();
export type RenameClientDocRequest = z.output<typeof RenameClientDocRequestSchema>;

export const RepayDebtRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
    sessionIds: z.array(SessionIdSchema).readonly(),
  })
  .readonly();
export type RepayDebtRequest = z.output<typeof RepayDebtRequestSchema>;

export const ReportBetterSchema = z.enum(["up", "down"]);
export type ReportBetter = z.output<typeof ReportBetterSchema>;

export const ReportCompareModeSchema = z.enum(["days-before", "month-before"]);
export type ReportCompareMode = z.output<typeof ReportCompareModeSchema>;

export const ReportPeriodKindSchema = z.enum(["month", "last-month", "30d", "quarter", "custom"]);
export type ReportPeriodKind = z.output<typeof ReportPeriodKindSchema>;

export const ReportFilterSchema = z
  .object({
    period: ReportPeriodKindSchema.optional(),
    from: LocalDateSchema.nullable().optional(),
    to: LocalDateSchema.nullable().optional(),
    compare: ReportCompareModeSchema.optional(),
    branchId: BranchIdSchema.nullable().optional(),
  })
  .readonly();
export type ReportFilter = z.output<typeof ReportFilterSchema>;

export const ReportValueAmountSchema = z
  .object({
    type: z.literal("amount"),
    amount: MoneySchema,
  })
  .readonly();
export type ReportValueAmount = z.output<typeof ReportValueAmountSchema>;

export const ReportValueCountSchema = z
  .object({
    type: z.literal("count"),
    count: z.int(),
  })
  .readonly();
export type ReportValueCount = z.output<typeof ReportValueCountSchema>;

export const ReportValuePercentSchema = z
  .object({
    type: z.literal("percent"),
    share: z.number(),
  })
  .readonly();
export type ReportValuePercent = z.output<typeof ReportValuePercentSchema>;

export const ReportValueSchema = z.discriminatedUnion("type", [ReportValueAmountSchema, ReportValueCountSchema, ReportValuePercentSchema]);
export type ReportValue = z.output<typeof ReportValueSchema>;

export const ReportsTableExportRequestSchema = z
  .object({
    filter: ReportFilterSchema.optional(),
    format: ExportFormatSchema.optional(),
  })
  .readonly();
export type ReportsTableExportRequest = z.output<typeof ReportsTableExportRequestSchema>;

export const ReportsTableRowSchema = z
  .object({
    reportId: z.string(),
    label: z.string(),
    value: ReportValueSchema,
    base: ReportValueSchema.nullable(),
    better: ReportBetterSchema,
  })
  .readonly();
export type ReportsTableRow = z.output<typeof ReportsTableRowSchema>;

export const ReportsTableResponseSchema = z
  .object({
    period: DateRangeSchema,
    basePeriod: DateRangeSchema,
    rows: z.array(ReportsTableRowSchema).readonly(),
  })
  .readonly();
export type ReportsTableResponse = z.output<typeof ReportsTableResponseSchema>;

export const RescheduleSessionRequestSchema = z
  .object({
    newDate: LocalDateSchema,
    newStartTime: LocalTimeSchema,
    newEndTime: LocalTimeSchema,
    newHallId: HallIdSchema,
  })
  .readonly();
export type RescheduleSessionRequest = z.output<typeof RescheduleSessionRequestSchema>;

export const ResendEmailStatusSchema = z.enum(["queued", "already_confirmed", "rate_limited"]);
export type ResendEmailStatus = z.output<typeof ResendEmailStatusSchema>;

export const ResendEmailConfirmationResponseSchema = z
  .object({
    status: ResendEmailStatusSchema,
    retryAfterSeconds: z.int32(),
  })
  .readonly();
export type ResendEmailConfirmationResponse = z.output<typeof ResendEmailConfirmationResponseSchema>;

export const ResetPasswordRequestSchema = z
  .object({
    token: z.string(),
    newPassword: z.string(),
  })
  .readonly();
export type ResetPasswordRequest = z.output<typeof ResetPasswordRequestSchema>;

export const RestoreClientRequestSchema = z
  .object({
    clientIds: z.array(ClientIdSchema).readonly(),
  })
  .readonly();
export type RestoreClientRequest = z.output<typeof RestoreClientRequestSchema>;

export const ReturnSaleRequestSchema = z
  .object({
    saleId: SaleIdSchema,
    amount: MoneySchema,
    reason: z.string(),
    cashAccountId: CashAccountIdSchema.nullable().optional(),
  })
  .readonly();
export type ReturnSaleRequest = z.output<typeof ReturnSaleRequestSchema>;

export const ReverseTransactionRequestSchema = z
  .object({
    transactionId: LedgerTransactionIdSchema,
    reason: z.string(),
  })
  .readonly();
export type ReverseTransactionRequest = z.output<typeof ReverseTransactionRequestSchema>;

export const RevokeMembershipRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
  })
  .readonly();
export type RevokeMembershipRequest = z.output<typeof RevokeMembershipRequestSchema>;

export const RoleItemSchema = z
  .object({
    id: z.uuid(),
    name: z.string(),
    permissions: z.array(UserPermissionSchema).readonly(),
  })
  .readonly();
export type RoleItem = z.output<typeof RoleItemSchema>;

export const RoleListResponseSchema = z
  .object({
    roles: z.array(RoleItemSchema).readonly(),
  })
  .readonly();
export type RoleListResponse = z.output<typeof RoleListResponseSchema>;

export const SaleCashPartSchemaSchema = z
  .object({
    cashAccountId: CashAccountIdSchema,
    cashAccountName: z.string(),
    amount: MoneySchema,
  })
  .readonly();
export type SaleCashPartSchema = z.output<typeof SaleCashPartSchemaSchema>;

export const SaleItemIdSchema = z.uuid().brand<"SaleItemId">();
export type SaleItemId = z.output<typeof SaleItemIdSchema>;

export const SaleItemKindSchema = z.enum(["MEMBERSHIP", "SERVICE"]);
export type SaleItemKind = z.output<typeof SaleItemKindSchema>;

export const SaleItemSchemaSchema = z
  .object({
    id: SaleItemIdSchema,
    kind: SaleItemKindSchema,
    name: z.string(),
    quantity: z.int32(),
    unitPrice: MoneySchema,
    amount: MoneySchema,
  })
  .readonly();
export type SaleItemSchema = z.output<typeof SaleItemSchemaSchema>;

export const SaleOperationSchemaSchema = z
  .object({
    id: LedgerTransactionIdSchema,
    kind: LedgerKindSchema,
    occurredOn: LocalDateSchema,
    amount: MoneySchema,
    cash: z.array(SaleCashPartSchemaSchema).readonly(),
    fromAdvance: MoneySchema,
    performedBy: PerformedBySchema.nullable(),
    comment: z.string().nullable(),
    reversed: z.boolean(),
    canReverse: z.boolean(),
  })
  .readonly();
export type SaleOperationSchema = z.output<typeof SaleOperationSchemaSchema>;

export const SaleDetailResponseSchema = z
  .object({
    id: SaleIdSchema,
    clientId: ClientIdSchema,
    soldOn: LocalDateSchema,
    performedBy: PerformedBySchema.nullable(),
    items: z.array(SaleItemSchemaSchema).readonly(),
    total: MoneySchema,
    paid: MoneySchema,
    returned: MoneySchema,
    debt: MoneySchema,
    paymentState: SalePaymentStateSchema,
    cancelledAt: InstantSchema.nullable(),
    cancelReason: z.string().nullable(),
    operations: z.array(SaleOperationSchemaSchema).readonly(),
  })
  .readonly();
export type SaleDetailResponse = z.output<typeof SaleDetailResponseSchema>;

export const SaleRequestSchema = z
  .object({
    saleId: SaleIdSchema,
  })
  .readonly();
export type SaleRequest = z.output<typeof SaleRequestSchema>;

export const SaveCashAccountRequestSchema = z
  .object({
    id: CashAccountIdSchema,
    name: z.string(),
    kind: CashAccountKindSchema,
    branchId: BranchIdSchema.nullable().optional(),
    openingBalance: MoneySchema.nullable().optional(),
    openingOn: LocalDateSchema.nullable().optional(),
  })
  .readonly();
export type SaveCashAccountRequest = z.output<typeof SaveCashAccountRequestSchema>;

export const SaveCashArticleRequestSchema = z
  .object({
    id: CashArticleIdSchema,
    name: z.string(),
    direction: CashDirectionSchema,
    parentId: CashArticleIdSchema.nullable().optional(),
    isGroup: z.boolean().optional(),
  })
  .readonly();
export type SaveCashArticleRequest = z.output<typeof SaveCashArticleRequestSchema>;

export const SaveCustomFieldsRequestSchema = z
  .object({
    entityType: z.string(),
    fields: z.array(CustomFieldDefinitionInputSchema).readonly(),
  })
  .readonly();
export type SaveCustomFieldsRequest = z.output<typeof SaveCustomFieldsRequestSchema>;

export const SaveTelegramGatewayTokenRequestSchema = z
  .object({
    token: z.string(),
  })
  .readonly();
export type SaveTelegramGatewayTokenRequest = z.output<typeof SaveTelegramGatewayTokenRequestSchema>;

export const ScheduleDisciplineSchemaSchema = z
  .object({
    id: DisciplineIdSchema,
    name: z.string(),
  })
  .readonly();
export type ScheduleDisciplineSchema = z.output<typeof ScheduleDisciplineSchemaSchema>;

export const ScheduleListRequestSchema = z
  .object({
    from: LocalDateSchema,
    to: LocalDateSchema,
    disciplineIds: z.array(DisciplineIdSchema).readonly().optional(),
    hallIds: z.array(HallIdSchema).readonly().optional(),
    employeeIds: z.array(EmployeeIdSchema).readonly().optional(),
    groupIds: z.array(GroupIdSchema).readonly().optional(),
  })
  .readonly();
export type ScheduleListRequest = z.output<typeof ScheduleListRequestSchema>;

export const SessionColorKeySchema = z.enum(["ORANGE", "PURPLE", "STEEL", "CYAN", "GREEN", "LIME", "LILAC", "GREY", "UNKNOWN"]);
export type SessionColorKey = z.output<typeof SessionColorKeySchema>;

export const ScheduleSessionSchemaSchema = z
  .object({
    id: SessionIdSchema,
    group: ScheduleGroupSchemaSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hall: ScheduleHallSchemaSchema,
    coaches: z.array(ScheduleCoachSchemaSchema).readonly(),
    disciplines: z.array(ScheduleDisciplineSchemaSchema).readonly(),
    status: SessionStatusSchema,
    colorKey: SessionColorKeySchema,
    coachesOverridden: z.boolean(),
    rescheduledFrom: LocalDateSchema.nullable(),
    isManual: z.boolean(),
  })
  .readonly();
export type ScheduleSessionSchema = z.output<typeof ScheduleSessionSchemaSchema>;

export const ScheduleListResponseSchema = z
  .object({
    sessions: z.array(ScheduleSessionSchemaSchema).readonly(),
  })
  .readonly();
export type ScheduleListResponse = z.output<typeof ScheduleListResponseSchema>;

export const ValidityInputSchema = z
  .object({
    from: LocalDateSchema,
    to: LocalDateSchema.nullable().optional(),
  })
  .readonly();
export type ValidityInput = z.output<typeof ValidityInputSchema>;

export const ScheduleSlotInputSchema = z
  .object({
    dayOfWeek: DayOfWeekSchema,
    startAt: LocalTimeSchema,
    endAt: LocalTimeSchema,
    hallId: HallIdSchema,
    hallName: z.string().nullable().optional(),
    validity: ValidityInputSchema.nullable().optional(),
  })
  .readonly();
export type ScheduleSlotInput = z.output<typeof ScheduleSlotInputSchema>;

export const ScheduleWidgetDetailResponseSchema = z
  .object({
    id: ScheduleWidgetIdSchema,
    name: z.string(),
    publicKey: z.string(),
    enabled: z.boolean(),
    horizon: z.int32().min(7).max(90),
    showCoaches: z.boolean(),
    showHall: z.boolean(),
    showDisciplines: z.boolean(),
    excludedGroupIds: z.array(GroupIdSchema).readonly(),
  })
  .readonly();
export type ScheduleWidgetDetailResponse = z.output<typeof ScheduleWidgetDetailResponseSchema>;

export const ScheduleWidgetIdRequestSchema = z
  .object({
    id: ScheduleWidgetIdSchema,
  })
  .readonly();
export type ScheduleWidgetIdRequest = z.output<typeof ScheduleWidgetIdRequestSchema>;

export const ScheduleWidgetListItemSchema = z
  .object({
    id: ScheduleWidgetIdSchema,
    name: z.string(),
    enabled: z.boolean(),
  })
  .readonly();
export type ScheduleWidgetListItem = z.output<typeof ScheduleWidgetListItemSchema>;

export const ScheduleWidgetListResponseSchema = z
  .object({
    widgets: z.array(ScheduleWidgetListItemSchema).readonly(),
  })
  .readonly();
export type ScheduleWidgetListResponse = z.output<typeof ScheduleWidgetListResponseSchema>;

export const SendEmployeeAccessRequestSchema = z
  .object({
    employeeId: EmployeeIdSchema,
    email: z.string(),
    password: z.string(),
  })
  .readonly();
export type SendEmployeeAccessRequest = z.output<typeof SendEmployeeAccessRequestSchema>;

export const SendMessageRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    channelIntegrationId: ChannelIntegrationIdSchema,
    body: z.string(),
    contactId: ClientContactIdSchema.nullable().optional(),
  })
  .readonly();
export type SendMessageRequest = z.output<typeof SendMessageRequestSchema>;

export const SendTelegramGatewayTestCodeRequestSchema = z
  .object({
    phone: z.string(),
  })
  .readonly();
export type SendTelegramGatewayTestCodeRequest = z.output<typeof SendTelegramGatewayTestCodeRequestSchema>;

export const SessionDebitPreviewRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
  })
  .readonly();
export type SessionDebitPreviewRequest = z.output<typeof SessionDebitPreviewRequestSchema>;

export const SessionDebitPreviewResponseSchema = z
  .object({
    participants: z.array(ParticipantDebitSchemaSchema).readonly(),
  })
  .readonly();
export type SessionDebitPreviewResponse = z.output<typeof SessionDebitPreviewResponseSchema>;

export const SessionDetailRequestSchema = z
  .object({
    id: SessionIdSchema,
  })
  .readonly();
export type SessionDetailRequest = z.output<typeof SessionDetailRequestSchema>;

export const SessionDetailResponseSchema = z
  .object({
    id: SessionIdSchema,
    groupId: GroupIdSchema,
    groupName: z.string(),
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hallId: HallIdSchema,
    status: z.string(),
    isManual: z.boolean(),
    isRescheduled: z.boolean(),
    notes: z.string().nullable(),
    employeeIds: z.array(EmployeeIdSchema).readonly(),
    isEmployeeAssignmentOverridden: z.boolean(),
  })
  .readonly();
export type SessionDetailResponse = z.output<typeof SessionDetailResponseSchema>;

export const SessionItemSchema = z
  .object({
    id: AuthSessionIdSchema,
    browser: z.string().nullable(),
    os: z.string().nullable(),
    platform: DevicePlatformSchema,
    ip: z.string().nullable(),
    createdAt: InstantSchema,
    lastSeenAt: InstantSchema,
    current: z.boolean(),
  })
  .readonly();
export type SessionItem = z.output<typeof SessionItemSchema>;

export const SessionJournalRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
  })
  .readonly();
export type SessionJournalRequest = z.output<typeof SessionJournalRequestSchema>;

export const SessionJournalResponseSchema = z
  .object({
    sessionId: SessionIdSchema,
    group: ScheduleGroupSchemaSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hall: ScheduleHallSchemaSchema,
    coaches: z.array(ScheduleCoachSchemaSchema).readonly(),
    status: SessionStatusSchema,
    hasStarted: z.boolean(),
    participants: z.array(JournalParticipantSchemaSchema).readonly(),
  })
  .readonly();
export type SessionJournalResponse = z.output<typeof SessionJournalResponseSchema>;

export const SessionListResponseSchema = z
  .object({
    items: z.array(SessionItemSchema).readonly(),
  })
  .readonly();
export type SessionListResponse = z.output<typeof SessionListResponseSchema>;

export const SetChannelEnabledRequestSchema = z
  .object({
    id: ChannelIntegrationIdSchema,
    enabled: z.boolean(),
  })
  .readonly();
export type SetChannelEnabledRequest = z.output<typeof SetChannelEnabledRequestSchema>;

export const SetClientAppEnabledRequestSchema = z
  .object({
    enabled: z.boolean(),
  })
  .readonly();
export type SetClientAppEnabledRequest = z.output<typeof SetClientAppEnabledRequestSchema>;

export const SetGroupDisciplinesRequestSchema = z
  .object({
    groupId: GroupIdSchema,
    disciplineIds: z.array(DisciplineIdSchema).readonly(),
  })
  .readonly();
export type SetGroupDisciplinesRequest = z.output<typeof SetGroupDisciplinesRequestSchema>;

export const SetGroupEmployeesRequestSchema = z
  .object({
    groupId: GroupIdSchema,
    employeeIds: z.array(EmployeeIdSchema).readonly(),
  })
  .readonly();
export type SetGroupEmployeesRequest = z.output<typeof SetGroupEmployeesRequestSchema>;

export const SetGroupScheduleRequestSchema = z
  .object({
    groupId: GroupIdSchema,
    effectiveFrom: LocalDateSchema.nullable().optional(),
    slots: z.array(ScheduleSlotInputSchema).readonly().optional(),
  })
  .readonly();
export type SetGroupScheduleRequest = z.output<typeof SetGroupScheduleRequestSchema>;

export const SetMedicalCertificateRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    validUntil: LocalDateSchema,
    uploadId: UploadIdSchema.nullable().optional(),
  })
  .readonly();
export type SetMedicalCertificateRequest = z.output<typeof SetMedicalCertificateRequestSchema>;

export const SetSessionEmployeesRequestSchema = z
  .object({
    sessionId: SessionIdSchema,
    employeeIds: z.array(EmployeeIdSchema).readonly(),
  })
  .readonly();
export type SetSessionEmployeesRequest = z.output<typeof SetSessionEmployeesRequestSchema>;

export const SetTelegramGatewayEnabledRequestSchema = z
  .object({
    enabled: z.boolean(),
  })
  .readonly();
export type SetTelegramGatewayEnabledRequest = z.output<typeof SetTelegramGatewayEnabledRequestSchema>;

export const SignUpRequestSchema = z
  .object({
    companyName: z.string().trim().min(1),
    userName: z.string().trim().min(1),
    login: z.string(),
    password: z.string(),
    timezone: z.string(),
    currency: CurrencySchema,
  })
  .readonly();
export type SignUpRequest = z.output<typeof SignUpRequestSchema>;

export const SportCatalogNamesSchemaSchema = z
  .object({
    ru: z.string(),
    en: z.string(),
  })
  .readonly();
export type SportCatalogNamesSchema = z.output<typeof SportCatalogNamesSchemaSchema>;

export const SportCatalogDisciplineSchemaSchema = z
  .object({
    key: z.string(),
    names: SportCatalogNamesSchemaSchema,
    aliases: z.array(z.string()).readonly(),
  })
  .readonly();
export type SportCatalogDisciplineSchema = z.output<typeof SportCatalogDisciplineSchemaSchema>;

export const SportCatalogSportSchemaSchema = z
  .object({
    key: z.string(),
    names: SportCatalogNamesSchemaSchema,
    disciplines: z.array(SportCatalogDisciplineSchemaSchema).readonly(),
  })
  .readonly();
export type SportCatalogSportSchema = z.output<typeof SportCatalogSportSchemaSchema>;

export const SportCatalogResponseSchema = z
  .object({
    sports: z.array(SportCatalogSportSchemaSchema).readonly(),
  })
  .readonly();
export type SportCatalogResponse = z.output<typeof SportCatalogResponseSchema>;

export const SwitchBranchRequestSchema = z
  .object({
    branchId: BranchIdSchema,
  })
  .readonly();
export type SwitchBranchRequest = z.output<typeof SwitchBranchRequestSchema>;

export const TariffPlanListRequestSchema = z
  .object({
    includeArchived: z.boolean().optional(),
  })
  .readonly();
export type TariffPlanListRequest = z.output<typeof TariffPlanListRequestSchema>;

export const TariffPlanSchemaSchema = z
  .object({
    id: TariffPlanIdSchema,
    name: z.string(),
    sessions: z.int32().nullable(),
    durationValue: z.int32(),
    durationUnit: DurationUnitSchema,
    price: MoneySchema,
    archived: z.boolean(),
  })
  .readonly();
export type TariffPlanSchema = z.output<typeof TariffPlanSchemaSchema>;

export const TariffPlanListResponseSchema = z
  .object({
    tariffs: z.array(TariffPlanSchemaSchema).readonly(),
  })
  .readonly();
export type TariffPlanListResponse = z.output<typeof TariffPlanListResponseSchema>;

export const TaskDetailRequestSchema = z
  .object({
    taskId: TaskIdSchema,
  })
  .readonly();
export type TaskDetailRequest = z.output<typeof TaskDetailRequestSchema>;

export const TaskStatusSchema = z.enum(["PENDING", "IN_PROGRESS", "PAUSED", "COMPLETED"]);
export type TaskStatus = z.output<typeof TaskStatusSchema>;

export const TaskDetailResponseSchema = z
  .object({
    id: TaskIdSchema,
    createdBy: EmployeeIdSchema.nullable(),
    createdByName: z.string().nullable(),
    assigneeId: EmployeeIdSchema.nullable(),
    assigneeName: z.string().nullable(),
    clientId: ClientIdSchema.nullable(),
    clientName: z.string().nullable(),
    title: z.string(),
    description: z.string(),
    status: TaskStatusSchema,
    dueDate: InstantSchema.nullable(),
    dueDateEnd: InstantSchema.nullable(),
    completedAt: InstantSchema.nullable(),
    createdAt: InstantSchema,
    attachments: z.array(UploadResponseSchema).readonly(),
  })
  .readonly();
export type TaskDetailResponse = z.output<typeof TaskDetailResponseSchema>;

export const TaskListItemSchemaSchema = z
  .object({
    id: TaskIdSchema,
    title: z.string(),
    assigneeId: EmployeeIdSchema.nullable(),
    assigneeName: z.string().nullable(),
    clientId: ClientIdSchema.nullable(),
    clientName: z.string().nullable(),
    status: TaskStatusSchema,
    dueDate: InstantSchema.nullable(),
    dueDateEnd: InstantSchema.nullable(),
  })
  .readonly();
export type TaskListItemSchema = z.output<typeof TaskListItemSchemaSchema>;

export const TaskListRequestSchema = z
  .object({
    onlyMine: z.boolean().optional(),
    statuses: z.array(TaskStatusSchema).readonly().optional(),
    dueDateFrom: InstantSchema.nullable().optional(),
    dueDateTo: InstantSchema.nullable().optional(),
    clientId: ClientIdSchema.nullable().optional(),
    searchText: z.string().nullable().optional(),
    limit: z.int32().optional(),
    offset: z.int32().optional(),
  })
  .readonly();
export type TaskListRequest = z.output<typeof TaskListRequestSchema>;

export const TaskListResponseSchema = z
  .object({
    tasks: z.array(TaskListItemSchemaSchema).readonly(),
    total: z.int32(),
  })
  .readonly();
export type TaskListResponse = z.output<typeof TaskListResponseSchema>;

export const TelegramGatewayBalanceSchemaSchema = z
  .object({
    amount: MoneySchema,
    at: InstantSchema,
  })
  .readonly();
export type TelegramGatewayBalanceSchema = z.output<typeof TelegramGatewayBalanceSchemaSchema>;

export const TelegramGatewayCodeOutcomeSchema = z.enum(["SENT", "UNDELIVERABLE", "NOT_CONFIGURED", "FAILED"]);
export type TelegramGatewayCodeOutcome = z.output<typeof TelegramGatewayCodeOutcomeSchema>;

export const TelegramGatewayIntegrationSchemaSchema = z
  .object({
    tokenMask: z.string(),
    enabled: z.boolean(),
    balance: TelegramGatewayBalanceSchemaSchema.nullable(),
  })
  .readonly();
export type TelegramGatewayIntegrationSchema = z.output<typeof TelegramGatewayIntegrationSchemaSchema>;

export const TelegramGatewaySettingsResponseSchema = z
  .object({
    integration: TelegramGatewayIntegrationSchemaSchema.nullable(),
  })
  .readonly();
export type TelegramGatewaySettingsResponse = z.output<typeof TelegramGatewaySettingsResponseSchema>;

export const TelegramGatewayTestCodeResponseSchema = z
  .object({
    outcome: TelegramGatewayCodeOutcomeSchema,
    reason: z.string().nullable(),
  })
  .readonly();
export type TelegramGatewayTestCodeResponse = z.output<typeof TelegramGatewayTestCodeResponseSchema>;

export const TerminateEmployeeSessionRequestSchema = z
  .object({
    employeeId: EmployeeIdSchema,
    sessionId: AuthSessionIdSchema,
  })
  .readonly();
export type TerminateEmployeeSessionRequest = z.output<typeof TerminateEmployeeSessionRequestSchema>;

export const TerminateSessionRequestSchema = z
  .object({
    sessionId: AuthSessionIdSchema,
  })
  .readonly();
export type TerminateSessionRequest = z.output<typeof TerminateSessionRequestSchema>;

export const TodaySessionItemSchema = z
  .object({
    sessionId: SessionIdSchema,
    groupName: z.string(),
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hallName: z.string(),
  })
  .readonly();
export type TodaySessionItem = z.output<typeof TodaySessionItemSchema>;

export const TodaySessionsResponseSchema = z
  .object({
    date: LocalDateSchema,
    sessions: z.array(TodaySessionItemSchema).readonly(),
  })
  .readonly();
export type TodaySessionsResponse = z.output<typeof TodaySessionsResponseSchema>;

export const TopUpAdvanceRequestSchema = z
  .object({
    clientId: ClientIdSchema,
    occurredOn: LocalDateSchema,
    payment: PaymentInputSchema,
    comment: z.string().nullable().optional(),
  })
  .readonly();
export type TopUpAdvanceRequest = z.output<typeof TopUpAdvanceRequestSchema>;

export const TransferCashRequestSchema = z
  .object({
    fromCashAccountId: CashAccountIdSchema,
    toCashAccountId: CashAccountIdSchema,
    amount: MoneySchema,
    occurredOn: LocalDateSchema,
    comment: z.string().nullable().optional(),
  })
  .readonly();
export type TransferCashRequest = z.output<typeof TransferCashRequestSchema>;

export const TriageMessageSchemaSchema = z
  .object({
    id: InboundReceiptIdSchema,
    body: z.string(),
    receivedAt: z.string(),
  })
  .readonly();
export type TriageMessageSchema = z.output<typeof TriageMessageSchemaSchema>;

export const TriageChatMessagesResponseSchema = z
  .object({
    messages: z.array(TriageMessageSchemaSchema).readonly(),
  })
  .readonly();
export type TriageChatMessagesResponse = z.output<typeof TriageChatMessagesResponseSchema>;

export const TriageChatRequestSchema = z
  .object({
    integrationId: ChannelIntegrationIdSchema,
    address: z.string(),
  })
  .readonly();
export type TriageChatRequest = z.output<typeof TriageChatRequestSchema>;

export const UnassignTaskRequestSchema = z
  .object({
    taskIds: z.array(TaskIdSchema).readonly(),
  })
  .readonly();
export type UnassignTaskRequest = z.output<typeof UnassignTaskRequestSchema>;

export const UnblockEmployeeRequestSchema = z
  .object({
    employeeId: EmployeeIdSchema,
  })
  .readonly();
export type UnblockEmployeeRequest = z.output<typeof UnblockEmployeeRequestSchema>;

export const UnclosedSessionItemSchema = z
  .object({
    sessionId: SessionIdSchema,
    groupName: z.string(),
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    endTime: LocalTimeSchema,
    hallName: z.string(),
  })
  .readonly();
export type UnclosedSessionItem = z.output<typeof UnclosedSessionItemSchema>;

export const UnclosedSessionsRequestSchema = z
  .object({
    limit: z.int32().optional(),
  })
  .readonly();
export type UnclosedSessionsRequest = z.output<typeof UnclosedSessionsRequestSchema>;

export const UnclosedSessionsResponseSchema = z
  .object({
    sessions: z.array(UnclosedSessionItemSchema).readonly(),
    total: z.int32(),
  })
  .readonly();
export type UnclosedSessionsResponse = z.output<typeof UnclosedSessionsResponseSchema>;

export const UnfreezeMembershipRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
  })
  .readonly();
export type UnfreezeMembershipRequest = z.output<typeof UnfreezeMembershipRequestSchema>;

export const UnpaidSessionSchemaSchema = z
  .object({
    sessionId: SessionIdSchema,
    date: LocalDateSchema,
    startTime: LocalTimeSchema,
    groupId: GroupIdSchema,
    groupName: z.string(),
  })
  .readonly();
export type UnpaidSessionSchema = z.output<typeof UnpaidSessionSchemaSchema>;

export const UnpaidSessionsRequestSchema = z
  .object({
    membershipId: MembershipIdSchema,
  })
  .readonly();
export type UnpaidSessionsRequest = z.output<typeof UnpaidSessionsRequestSchema>;

export const UnpaidSessionsResponseSchema = z
  .object({
    sessions: z.array(UnpaidSessionSchemaSchema).readonly(),
  })
  .readonly();
export type UnpaidSessionsResponse = z.output<typeof UnpaidSessionsResponseSchema>;

export const UpdateAttendanceControlSettingsRequestSchema = z
  .object({
    overdueTaskEnabled: z.boolean(),
    overdueTaskDelayMinutes: z.int32(),
  })
  .readonly();
export type UpdateAttendanceControlSettingsRequest = z.output<typeof UpdateAttendanceControlSettingsRequestSchema>;

export const UpdateAttendanceLabelRequestSchema = z
  .object({
    id: AttendanceLabelIdSchema,
    name: z.string(),
    position: z.int32(),
  })
  .readonly();
export type UpdateAttendanceLabelRequest = z.output<typeof UpdateAttendanceLabelRequestSchema>;

export const UpdateChannelIntegrationRequestSchema = z
  .object({
    id: ChannelIntegrationIdSchema,
    name: z.string().trim().min(1),
    config: ChannelConfigChangeSchema,
  })
  .readonly();
export type UpdateChannelIntegrationRequest = z.output<typeof UpdateChannelIntegrationRequestSchema>;

export const UpdateClientCardSectionsRequestSchema = z
  .object({
    tasks: z.boolean(),
    notes: z.boolean(),
    chat: z.boolean(),
    documents: z.boolean(),
  })
  .readonly();
export type UpdateClientCardSectionsRequest = z.output<typeof UpdateClientCardSectionsRequestSchema>;

export const UpdateDisciplineRequestSchema = z
  .object({
    id: DisciplineIdSchema,
    name: z.string().trim().min(1),
  })
  .readonly();
export type UpdateDisciplineRequest = z.output<typeof UpdateDisciplineRequestSchema>;

export const UpdateEmployeeRequestSchema = z
  .object({
    id: EmployeeIdSchema,
    name: z.string().trim().min(1),
    phoneNo: z.string().nullable().optional(),
    email: z.string().nullable().optional(),
    avatarId: UploadIdSchema.nullable().optional(),
    roleIds: z.array(z.uuid()).readonly().optional(),
    grantedPermissions: z.array(UserPermissionSchema).readonly().optional(),
    revokedPermissions: z.array(UserPermissionSchema).readonly().optional(),
    allBranchesAccess: z.boolean().optional(),
    branchIds: z.array(BranchIdSchema).readonly().optional(),
  })
  .readonly();
export type UpdateEmployeeRequest = z.output<typeof UpdateEmployeeRequestSchema>;

export const UpdateHallRequestSchema = z
  .object({
    id: HallIdSchema,
    name: z.string().trim().min(1),
  })
  .readonly();
export type UpdateHallRequest = z.output<typeof UpdateHallRequestSchema>;

export const UpdateLeadSourceRequestSchema = z
  .object({
    id: LeadSourceIdSchema,
    name: z.string().trim().min(1),
    description: z.string().optional(),
  })
  .readonly();
export type UpdateLeadSourceRequest = z.output<typeof UpdateLeadSourceRequestSchema>;

export const UpdateMeRequestSchema = z
  .object({
    name: z.string().trim().min(1),
    avatarId: UploadIdSchema.nullable().optional(),
  })
  .readonly();
export type UpdateMeRequest = z.output<typeof UpdateMeRequestSchema>;

export const UpdateMedicalCertificateSettingsRequestSchema = z
  .object({
    enabled: z.boolean(),
  })
  .readonly();
export type UpdateMedicalCertificateSettingsRequest = z.output<typeof UpdateMedicalCertificateSettingsRequestSchema>;

export const UpdateOrgSettingsRequestSchema = z
  .object({
    name: z.string().trim().min(1),
    timezone: z.string(),
  })
  .readonly();
export type UpdateOrgSettingsRequest = z.output<typeof UpdateOrgSettingsRequestSchema>;

export const UpdateRoleRequestSchema = z
  .object({
    id: z.uuid(),
    name: z.string().trim().min(1),
    permissions: z.array(UserPermissionSchema).readonly(),
  })
  .readonly();
export type UpdateRoleRequest = z.output<typeof UpdateRoleRequestSchema>;

export const UpdateTariffPlanRequestSchema = z
  .object({
    id: TariffPlanIdSchema,
    name: z.string().trim().min(1),
    sessions: z.int32().positive().nullable(),
    durationValue: z.int32().positive(),
    durationUnit: DurationUnitSchema,
    price: MoneySchema,
  })
  .readonly();
export type UpdateTariffPlanRequest = z.output<typeof UpdateTariffPlanRequestSchema>;

export const UpdateTaskRequestSchema = z
  .object({
    id: TaskIdSchema,
    title: z.string().trim().min(1),
    description: z.string(),
    clientId: ClientIdSchema.nullable(),
    dueDate: InstantSchema.nullable(),
    dueDateEnd: InstantSchema.nullable(),
  })
  .readonly();
export type UpdateTaskRequest = z.output<typeof UpdateTaskRequestSchema>;

export const UpdateTaskStatusRequestSchema = z
  .object({
    taskIds: z.array(TaskIdSchema).readonly(),
    status: TaskStatusSchema,
  })
  .readonly();
export type UpdateTaskStatusRequest = z.output<typeof UpdateTaskStatusRequestSchema>;

export const UploadInfoRequestSchema = z
  .object({
    id: UploadIdSchema,
  })
  .readonly();
export type UploadInfoRequest = z.output<typeof UploadInfoRequestSchema>;

export const YookassaAmountSchema = z
  .object({
    value: z.string(),
    currency: z.string(),
  })
  .readonly();
export type YookassaAmount = z.output<typeof YookassaAmountSchema>;

export const YookassaWebhookPaymentSchema = z
  .object({
    id: z.string(),
    status: z.string(),
    amount: YookassaAmountSchema,
  })
  .readonly();
export type YookassaWebhookPayment = z.output<typeof YookassaWebhookPaymentSchema>;

export const YookassaWebhookSchema = z
  .object({
    type: z.string(),
    event: z.string(),
    object: YookassaWebhookPaymentSchema,
  })
  .readonly();
export type YookassaWebhook = z.output<typeof YookassaWebhookSchema>;

/** Все эндпоинты API: путь без `/api/` → метод, формат запроса и ответа. */
export const endpoints = {
  "assistant/dialogs/create": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AssistantDialogResponseSchema,
  },
  "assistant/dialogs/current": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AssistantDialogResponseSchema,
  },
  "assistant/drafts/confirm": {
    method: "POST",
    in: "body",
    request: AssistantConfirmRequestSchema,
    out: "json",
    response: AssistantConfirmResponseSchema,
  },
  "assistant/imports/confirm": {
    method: "POST",
    in: "body",
    request: AssistantImportConfirmRequestSchema,
    out: "json",
    response: AssistantImportConfirmResponseSchema,
  },
  "assistant/messages/send": {
    method: "POST",
    in: "body",
    request: AssistantSendRequestSchema,
    out: "json",
    response: AssistantDialogResponseSchema,
  },
  "assistant/settings": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AssistantSettingsResponseSchema,
  },
  "assistant/settings/update": {
    method: "POST",
    in: "body",
    request: AssistantSettingsRequestSchema,
    out: "json",
    response: AssistantSettingsResponseSchema,
  },
  "assistant/status": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AssistantStatusResponseSchema,
  },
  "attendance-labels/archive": {
    method: "POST",
    in: "body",
    request: AttendanceLabelRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "attendance-labels/create": {
    method: "POST",
    in: "body",
    request: CreateAttendanceLabelRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "attendance-labels/list": {
    method: "GET",
    in: "query",
    request: AttendanceLabelListRequestSchema,
    out: "json",
    response: AttendanceLabelListResponseSchema,
  },
  "attendance-labels/restore": {
    method: "POST",
    in: "body",
    request: AttendanceLabelRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "attendance-labels/update": {
    method: "POST",
    in: "body",
    request: UpdateAttendanceLabelRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "attendance/client": {
    method: "GET",
    in: "query",
    request: ClientAttendanceRequestSchema,
    out: "json",
    response: ClientAttendanceResponseSchema,
  },
  "attendance/group": {
    method: "GET",
    in: "query",
    request: GroupAttendanceRequestSchema,
    out: "json",
    response: GroupAttendanceResponseSchema,
  },
  "audit/log": {
    method: "GET",
    in: "query",
    request: AuditLogListRequestSchema,
    out: "json",
    response: AuditLogListResponseSchema,
  },
  "audit/log/users": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AuditLogUsersResponseSchema,
  },
  "auth/branches": {
    method: "POST",
    in: "body",
    request: AuthBranchesRequestSchema,
    out: "json",
    response: AuthBranchesResponseSchema,
  },
  "auth/confirm-email": {
    method: "POST",
    in: "body",
    request: ConfirmEmailRequestSchema,
    out: "json",
    response: ConfirmEmailResponseSchema,
  },
  "auth/forgot-password": {
    method: "POST",
    in: "body",
    request: ForgotPasswordRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "auth/login": {
    method: "POST",
    in: "body",
    request: LoginRequestSchema,
    out: "json",
    response: LoginResponseSchema,
  },
  "auth/logout": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "auth/me": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AuthMeResponseSchema,
  },
  "auth/me/change-password": {
    method: "POST",
    in: "body",
    request: ChangePasswordRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "auth/me/resend-email-confirmation": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ResendEmailConfirmationResponseSchema,
  },
  "auth/me/update": {
    method: "POST",
    in: "body",
    request: UpdateMeRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "auth/my-branches": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AuthBranchesResponseSchema,
  },
  "auth/refresh-token": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: LoginResponseSchema,
  },
  "auth/reset-password": {
    method: "POST",
    in: "body",
    request: ResetPasswordRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "auth/sessions": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: SessionListResponseSchema,
  },
  "auth/sessions/terminate": {
    method: "POST",
    in: "body",
    request: TerminateSessionRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "auth/sessions/terminate-others": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "auth/sign-up": {
    method: "POST",
    in: "body",
    request: SignUpRequestSchema,
    out: "json",
    response: LoginResponseSchema,
  },
  "auth/switch-branch": {
    method: "POST",
    in: "body",
    request: SwitchBranchRequestSchema,
    out: "json",
    response: LoginResponseSchema,
  },
  "branches/create": {
    method: "POST",
    in: "body",
    request: BranchCreateRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "branches/delete": {
    method: "POST",
    in: "body",
    request: DeleteBranchRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "branches/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: BranchListResponseSchema,
  },
  "branches/update": {
    method: "POST",
    in: "body",
    request: BranchUpdateRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "channels/create": {
    method: "POST",
    in: "body",
    request: CreateChannelIntegrationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "channels/delete": {
    method: "POST",
    in: "body",
    request: DeleteChannelIntegrationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "channels/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ChannelListResponseSchema,
  },
  "channels/set-enabled": {
    method: "POST",
    in: "body",
    request: SetChannelEnabledRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "channels/update": {
    method: "POST",
    in: "body",
    request: UpdateChannelIntegrationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "checkout/yookassa": {
    method: "POST",
    in: "body",
    request: YookassaWebhookSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app-admin/bulk-invite": {
    method: "POST",
    in: "body",
    request: ClientAppBulkInviteRequestSchema,
    out: "json",
    response: ClientAppBulkInviteResponseSchema,
  },
  "client-app-admin/client": {
    method: "GET",
    in: "query",
    request: ClientAppClientRequestSchema,
    out: "json",
    response: ClientAppClientAccessResponseSchema,
  },
  "client-app-admin/disable": {
    method: "POST",
    in: "body",
    request: ClientAppPhoneRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "client-app-admin/invite": {
    method: "POST",
    in: "body",
    request: ClientAppClientRequestSchema,
    out: "json",
    response: ClientAppInviteResponseSchema,
  },
  "client-app-admin/invite-preview": {
    method: "POST",
    in: "body",
    request: ClientAppBulkInviteRequestSchema,
    out: "json",
    response: ClientAppInvitePreviewResponseSchema,
  },
  "client-app-admin/remind": {
    method: "POST",
    in: "body",
    request: ClientAppPhoneRequestSchema,
    out: "json",
    response: ClientAppInviteResponseSchema,
  },
  "client-app-admin/set-enabled": {
    method: "POST",
    in: "body",
    request: SetClientAppEnabledRequestSchema,
    out: "json",
    response: ClientAppSettingsResponseSchema,
  },
  "client-app-admin/settings": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ClientAppSettingsResponseSchema,
  },
  "clients/add-to-group": {
    method: "POST",
    in: "body",
    request: AddClientsToGroupRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/add-to-groups": {
    method: "POST",
    in: "body",
    request: AddClientToGroupsRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/archive": {
    method: "POST",
    in: "body",
    request: ArchiveClientRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/create": {
    method: "POST",
    in: "body",
    request: CreateClientRequestSchema,
    out: "json",
    response: ClientDetailResponseSchema,
  },
  "clients/detail": {
    method: "GET",
    in: "query",
    request: ClientDetailRequestSchema,
    out: "json",
    response: ClientDetailResponseSchema,
  },
  "clients/docs/attach": {
    method: "POST",
    in: "body",
    request: AttachClientDocRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/docs/delete": {
    method: "POST",
    in: "body",
    request: DeleteClientDocRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/docs/rename": {
    method: "POST",
    in: "body",
    request: RenameClientDocRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/edit": {
    method: "POST",
    in: "body",
    request: EditClientRequestSchema,
    out: "json",
    response: ClientDetailResponseSchema,
  },
  "clients/export": {
    method: "POST",
    in: "body",
    request: ClientExportRequestSchema,
    out: "file",
    response: z.instanceof(Blob),
  },
  "clients/import/commit": {
    method: "POST",
    in: "body",
    request: ClientImportCommitRequestSchema,
    out: "json",
    response: ClientImportCommitResponseSchema,
  },
  "clients/import/parse": {
    method: "POST",
    in: "body",
    request: ClientImportParseRequestSchema,
    out: "json",
    response: ClientImportParseResponseSchema,
  },
  "clients/list": {
    method: "POST",
    in: "body",
    request: ClientListRequestSchema,
    out: "json",
    response: ClientListResponseSchema,
  },
  "clients/medical-certificate/clear": {
    method: "POST",
    in: "body",
    request: MedicalCertificateClientRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/medical-certificate/confirm": {
    method: "POST",
    in: "body",
    request: ConfirmMedicalCertificateRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/medical-certificate/reject": {
    method: "POST",
    in: "body",
    request: MedicalCertificateClientRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/medical-certificate/set": {
    method: "POST",
    in: "body",
    request: SetMedicalCertificateRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/notes/add": {
    method: "POST",
    in: "body",
    request: AddClientNoteRequestSchema,
    out: "json",
    response: ClientNotesListResponseSchema,
  },
  "clients/notes/delete": {
    method: "POST",
    in: "body",
    request: DeleteClientNoteRequestSchema,
    out: "json",
    response: ClientNotesListResponseSchema,
  },
  "clients/notes/edit": {
    method: "POST",
    in: "body",
    request: EditClientNoteRequestSchema,
    out: "json",
    response: ClientNotesListResponseSchema,
  },
  "clients/notes/list": {
    method: "GET",
    in: "query",
    request: ClientNotesListRequestSchema,
    out: "json",
    response: ClientNotesListResponseSchema,
  },
  "clients/remove-from-group": {
    method: "POST",
    in: "body",
    request: RemoveClientFromGroupRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/restore": {
    method: "POST",
    in: "body",
    request: RestoreClientRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "clients/unpaid-sessions": {
    method: "POST",
    in: "body",
    request: ClientUnpaidSessionsRequestSchema,
    out: "json",
    response: UnpaidSessionsResponseSchema,
  },
  "custom-fields/list": {
    method: "GET",
    in: "query",
    request: CustomFieldsListRequestSchema,
    out: "json",
    response: z.array(CustomFieldDefinitionSchema).readonly(),
  },
  "custom-fields/save": {
    method: "POST",
    in: "body",
    request: SaveCustomFieldsRequestSchema,
    out: "json",
    response: z.array(CustomFieldDefinitionSchema).readonly(),
  },
  "disciplines/create": {
    method: "POST",
    in: "body",
    request: CreateDisciplineRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "disciplines/delete": {
    method: "POST",
    in: "body",
    request: DeleteDisciplineRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "disciplines/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: DisciplineListResponseSchema,
  },
  "disciplines/update": {
    method: "POST",
    in: "body",
    request: UpdateDisciplineRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "display-settings": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: DisplaySettingsSchema,
  },
  "display-settings/update": {
    method: "POST",
    in: "body",
    request: DisplaySettingsInputSchema,
    out: "json",
    response: DisplaySettingsSchema,
  },
  "employees/block": {
    method: "POST",
    in: "body",
    request: BlockEmployeeRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "employees/create": {
    method: "POST",
    in: "body",
    request: CreateEmployeeRequestSchema,
    out: "json",
    response: EmployeeListItemSchema,
  },
  "employees/detail": {
    method: "GET",
    in: "query",
    request: EmployeeDetailRequestSchema,
    out: "json",
    response: EmployeeDetailResponseSchema,
  },
  "employees/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: EmployeeListResponseSchema,
  },
  "employees/roles": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: RoleListResponseSchema,
  },
  "employees/roles/create": {
    method: "POST",
    in: "body",
    request: CreateRoleRequestSchema,
    out: "json",
    response: RoleItemSchema,
  },
  "employees/roles/update": {
    method: "POST",
    in: "body",
    request: UpdateRoleRequestSchema,
    out: "json",
    response: RoleItemSchema,
  },
  "employees/send-access": {
    method: "POST",
    in: "body",
    request: SendEmployeeAccessRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "employees/sessions": {
    method: "GET",
    in: "query",
    request: EmployeeSessionsRequestSchema,
    out: "json",
    response: SessionListResponseSchema,
  },
  "employees/sessions/terminate": {
    method: "POST",
    in: "body",
    request: TerminateEmployeeSessionRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "employees/unblock": {
    method: "POST",
    in: "body",
    request: UnblockEmployeeRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "employees/update": {
    method: "POST",
    in: "body",
    request: UpdateEmployeeRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/advance/adjust": {
    method: "POST",
    in: "body",
    request: AdjustAdvanceRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/advance/payout": {
    method: "POST",
    in: "body",
    request: PayoutAdvanceRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/advance/top-up": {
    method: "POST",
    in: "body",
    request: TopUpAdvanceRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/cash-accounts": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: CashAccountBalancesResponseSchema,
  },
  "finance/cash-accounts/archive": {
    method: "POST",
    in: "body",
    request: ArchiveCashAccountRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/cash-accounts/save": {
    method: "POST",
    in: "body",
    request: SaveCashAccountRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/cash-articles": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: CashArticlesResponseSchema,
  },
  "finance/cash-articles/archive": {
    method: "POST",
    in: "body",
    request: ArchiveCashArticleRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/cash-articles/save": {
    method: "POST",
    in: "body",
    request: SaveCashArticleRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/cash-flow": {
    method: "POST",
    in: "body",
    request: CashFlowReportRequestSchema,
    out: "json",
    response: CashFlowReportResponseSchema,
  },
  "finance/cash-flow/export": {
    method: "POST",
    in: "body",
    request: CashFlowReportRequestSchema,
    out: "file",
    response: z.instanceof(Blob),
  },
  "finance/client-ledger": {
    method: "POST",
    in: "body",
    request: ClientLedgerRequestSchema,
    out: "json",
    response: ClientLedgerResponseSchema,
  },
  "finance/client-payment-options": {
    method: "POST",
    in: "body",
    request: ClientLedgerRequestSchema,
    out: "json",
    response: ClientLedgerResponseSchema,
  },
  "finance/expense": {
    method: "POST",
    in: "body",
    request: CashOperationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/income": {
    method: "POST",
    in: "body",
    request: CashOperationRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/journal": {
    method: "POST",
    in: "body",
    request: CashJournalRequestSchema,
    out: "json",
    response: CashJournalResponseSchema,
  },
  "finance/journal/export": {
    method: "POST",
    in: "body",
    request: CashJournalRequestSchema,
    out: "file",
    response: z.instanceof(Blob),
  },
  "finance/operations/reverse": {
    method: "POST",
    in: "body",
    request: ReverseTransactionRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/payments/reverse": {
    method: "POST",
    in: "body",
    request: ReverseTransactionRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "finance/transfer": {
    method: "POST",
    in: "body",
    request: TransferCashRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "groups/create": {
    method: "POST",
    in: "body",
    request: GroupCreateRequestSchema,
    out: "json",
    response: GroupDetailResponseSchema,
  },
  "groups/detail": {
    method: "GET",
    in: "query",
    request: GroupDetailRequestSchema,
    out: "json",
    response: GroupDetailResponseSchema,
  },
  "groups/edit": {
    method: "POST",
    in: "body",
    request: EditGroupRequestSchema,
    out: "json",
    response: GroupDetailResponseSchema,
  },
  "groups/list": {
    method: "POST",
    in: "body",
    request: GroupListRequestSchema,
    out: "json",
    response: GroupListResponseSchema,
  },
  "groups/list-for-select": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: z.array(GroupSelectItemSchema).readonly(),
  },
  "groups/roster": {
    method: "GET",
    in: "query",
    request: GroupRosterRequestSchema,
    out: "json",
    response: GroupRosterResponseSchema,
  },
  "groups/sessions": {
    method: "GET",
    in: "query",
    request: GroupSessionsRequestSchema,
    out: "json",
    response: GroupSessionsResponseSchema,
  },
  "groups/set-disciplines": {
    method: "POST",
    in: "body",
    request: SetGroupDisciplinesRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "groups/set-employees": {
    method: "POST",
    in: "body",
    request: SetGroupEmployeesRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "groups/set-schedule": {
    method: "POST",
    in: "body",
    request: SetGroupScheduleRequestSchema,
    out: "json",
    response: GroupDetailResponseSchema,
  },
  "halls/create": {
    method: "POST",
    in: "body",
    request: CreateHallRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "halls/delete": {
    method: "POST",
    in: "body",
    request: DeleteHallRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "halls/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: HallListResponseSchema,
  },
  "halls/update": {
    method: "POST",
    in: "body",
    request: UpdateHallRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "home/today-sessions": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: TodaySessionsResponseSchema,
  },
  "home/unclosed-sessions": {
    method: "GET",
    in: "query",
    request: UnclosedSessionsRequestSchema,
    out: "json",
    response: UnclosedSessionsResponseSchema,
  },
  "lead-sources/create": {
    method: "POST",
    in: "body",
    request: CreateLeadSourceRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "lead-sources/delete": {
    method: "POST",
    in: "body",
    request: DeleteLeadSourceRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "lead-sources/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: LeadSourceListResponseSchema,
  },
  "lead-sources/update": {
    method: "POST",
    in: "body",
    request: UpdateLeadSourceRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/close": {
    method: "POST",
    in: "body",
    request: CloseMembershipRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/extend": {
    method: "POST",
    in: "body",
    request: ExtendMembershipRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/freeze": {
    method: "POST",
    in: "body",
    request: FreezeMembershipRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/history": {
    method: "POST",
    in: "body",
    request: MembershipHistoryRequestSchema,
    out: "json",
    response: MembershipHistoryResponseSchema,
  },
  "memberships/issue": {
    method: "POST",
    in: "body",
    request: IssueMembershipRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/list": {
    method: "POST",
    in: "body",
    request: MembershipListRequestSchema,
    out: "json",
    response: MembershipListResponseSchema,
  },
  "memberships/repay-debt": {
    method: "POST",
    in: "body",
    request: RepayDebtRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/revoke": {
    method: "POST",
    in: "body",
    request: RevokeMembershipRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/unfreeze": {
    method: "POST",
    in: "body",
    request: UnfreezeMembershipRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "memberships/unpaid-sessions": {
    method: "POST",
    in: "body",
    request: UnpaidSessionsRequestSchema,
    out: "json",
    response: UnpaidSessionsResponseSchema,
  },
  "messaging/channels": {
    method: "GET",
    in: "query",
    request: ClientChannelsRequestSchema,
    out: "json",
    response: ClientChannelsResponseSchema,
  },
  "messaging/conversation": {
    method: "GET",
    in: "query",
    request: ConversationRequestSchema,
    out: "json",
    response: ConversationResponseSchema,
  },
  "messaging/conversation/read": {
    method: "POST",
    in: "body",
    request: MarkConversationReadRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "messaging/inbox/counter": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: InboxCounterResponseSchema,
  },
  "messaging/inbox/list": {
    method: "GET",
    in: "query",
    request: InboxListRequestSchema,
    out: "json",
    response: InboxListResponseSchema,
  },
  "messaging/send": {
    method: "POST",
    in: "body",
    request: SendMessageRequestSchema,
    out: "json",
    response: ConversationResponseSchema,
  },
  "messaging/triage/assign": {
    method: "POST",
    in: "body",
    request: AssignChatRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "messaging/triage/chat": {
    method: "GET",
    in: "query",
    request: TriageChatRequestSchema,
    out: "json",
    response: TriageChatMessagesResponseSchema,
  },
  "notifications": {
    method: "GET",
    in: "query",
    request: NotificationsRequestSchema,
    out: "json",
    response: NotificationsResponseSchema,
  },
  "notifications/mark-all-read": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "notifications/mark-as-read": {
    method: "POST",
    in: "body",
    request: MarkNotificationsReadRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "org-balance/detail": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: OrgBalanceDetailResponseSchema,
  },
  "org/attendance-control": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: AttendanceControlSettingsResponseSchema,
  },
  "org/attendance-control/update": {
    method: "POST",
    in: "body",
    request: UpdateAttendanceControlSettingsRequestSchema,
    out: "json",
    response: AttendanceControlSettingsResponseSchema,
  },
  "org/client-card": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ClientCardSectionsResponseSchema,
  },
  "org/client-card/update": {
    method: "POST",
    in: "body",
    request: UpdateClientCardSectionsRequestSchema,
    out: "json",
    response: ClientCardSectionsResponseSchema,
  },
  "org/medical-certificates": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: MedicalCertificateSettingsResponseSchema,
  },
  "org/medical-certificates/update": {
    method: "POST",
    in: "body",
    request: UpdateMedicalCertificateSettingsRequestSchema,
    out: "json",
    response: MedicalCertificateSettingsResponseSchema,
  },
  "org/settings": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: OrgSettingsResponseSchema,
  },
  "org/settings/update": {
    method: "POST",
    in: "body",
    request: UpdateOrgSettingsRequestSchema,
    out: "json",
    response: OrgSettingsResponseSchema,
  },
  "payments/initiate": {
    method: "POST",
    in: "body",
    request: InitiatePaymentRequestSchema,
    out: "json",
    response: PaymentUrlResponseSchema,
  },
  "public/schedule-widget": {
    method: "GET",
    in: "query",
    request: PublicScheduleRequestSchema,
    out: "json",
    response: PublicScheduleResponseSchema,
  },
  "reports/table": {
    method: "POST",
    in: "body",
    request: ReportFilterSchema,
    out: "json",
    response: ReportsTableResponseSchema,
  },
  "reports/table/export": {
    method: "POST",
    in: "body",
    request: ReportsTableExportRequestSchema,
    out: "file",
    response: z.instanceof(Blob),
  },
  "sales/cancel": {
    method: "POST",
    in: "body",
    request: CancelSaleRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "sales/create": {
    method: "POST",
    in: "body",
    request: CreateSaleRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "sales/detail": {
    method: "POST",
    in: "body",
    request: SaleRequestSchema,
    out: "json",
    response: SaleDetailResponseSchema,
  },
  "sales/pay": {
    method: "POST",
    in: "body",
    request: PaySaleRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "sales/return": {
    method: "POST",
    in: "body",
    request: ReturnSaleRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "schedule-widgets/create": {
    method: "POST",
    in: "body",
    request: CreateScheduleWidgetRequestSchema,
    out: "json",
    response: ScheduleWidgetDetailResponseSchema,
  },
  "schedule-widgets/delete": {
    method: "POST",
    in: "body",
    request: ScheduleWidgetIdRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "schedule-widgets/detail": {
    method: "GET",
    in: "query",
    request: ScheduleWidgetIdRequestSchema,
    out: "json",
    response: ScheduleWidgetDetailResponseSchema,
  },
  "schedule-widgets/edit": {
    method: "POST",
    in: "body",
    request: EditScheduleWidgetRequestSchema,
    out: "json",
    response: ScheduleWidgetDetailResponseSchema,
  },
  "schedule-widgets/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: ScheduleWidgetListResponseSchema,
  },
  "schedule-widgets/regenerate-key": {
    method: "POST",
    in: "body",
    request: ScheduleWidgetIdRequestSchema,
    out: "json",
    response: ScheduleWidgetDetailResponseSchema,
  },
  "schedule/list": {
    method: "POST",
    in: "body",
    request: ScheduleListRequestSchema,
    out: "json",
    response: ScheduleListResponseSchema,
  },
  "sessions/complete": {
    method: "POST",
    in: "body",
    request: CompleteSessionRequestSchema,
    out: "json",
    response: SessionJournalResponseSchema,
  },
  "sessions/create": {
    method: "POST",
    in: "body",
    request: CreateSessionRequestSchema,
    out: "json",
    response: SessionDetailResponseSchema,
  },
  "sessions/debit-preview": {
    method: "GET",
    in: "query",
    request: SessionDebitPreviewRequestSchema,
    out: "json",
    response: SessionDebitPreviewResponseSchema,
  },
  "sessions/detail": {
    method: "GET",
    in: "query",
    request: SessionDetailRequestSchema,
    out: "json",
    response: SessionDetailResponseSchema,
  },
  "sessions/journal": {
    method: "GET",
    in: "query",
    request: SessionJournalRequestSchema,
    out: "json",
    response: SessionJournalResponseSchema,
  },
  "sessions/journal/add-participant": {
    method: "POST",
    in: "body",
    request: JournalParticipantRequestSchema,
    out: "json",
    response: SessionJournalResponseSchema,
  },
  "sessions/journal/mark": {
    method: "POST",
    in: "body",
    request: MarkAttendanceRequestSchema,
    out: "json",
    response: SessionJournalResponseSchema,
  },
  "sessions/journal/mark-remaining-absent": {
    method: "POST",
    in: "body",
    request: MarkRemainingAbsentRequestSchema,
    out: "json",
    response: SessionJournalResponseSchema,
  },
  "sessions/journal/remove-participant": {
    method: "POST",
    in: "body",
    request: JournalParticipantRequestSchema,
    out: "json",
    response: SessionJournalResponseSchema,
  },
  "sessions/set-employees": {
    method: "POST",
    in: "body",
    request: SetSessionEmployeesRequestSchema,
    out: "json",
    response: SessionDetailResponseSchema,
  },
  "sessions/{id}/cancel": {
    method: "POST",
    in: "none",
    request: z.undefined(),
    out: "empty",
    response: z.undefined(),
  },
  "sessions/{id}/reschedule": {
    method: "POST",
    in: "body",
    request: RescheduleSessionRequestSchema,
    out: "json",
    response: SessionDetailResponseSchema,
  },
  "sport-catalog/list": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: SportCatalogResponseSchema,
  },
  "tariffs/archive": {
    method: "POST",
    in: "body",
    request: ArchiveTariffPlanRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "tariffs/create": {
    method: "POST",
    in: "body",
    request: CreateTariffPlanRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "tariffs/list": {
    method: "POST",
    in: "body",
    request: TariffPlanListRequestSchema,
    out: "json",
    response: TariffPlanListResponseSchema,
  },
  "tariffs/update": {
    method: "POST",
    in: "body",
    request: UpdateTariffPlanRequestSchema,
    out: "empty",
    response: z.undefined(),
  },
  "tasks/assign": {
    method: "POST",
    in: "body",
    request: AssignTaskRequestSchema,
    out: "json",
    response: BulkUpdateTasksResponseSchema,
  },
  "tasks/attach": {
    method: "POST",
    in: "body",
    request: AttachTaskUploadRequestSchema,
    out: "json",
    response: TaskDetailResponseSchema,
  },
  "tasks/create": {
    method: "POST",
    in: "body",
    request: CreateTaskRequestSchema,
    out: "json",
    response: TaskDetailResponseSchema,
  },
  "tasks/detach": {
    method: "POST",
    in: "body",
    request: DetachTaskUploadRequestSchema,
    out: "json",
    response: TaskDetailResponseSchema,
  },
  "tasks/detail": {
    method: "POST",
    in: "body",
    request: TaskDetailRequestSchema,
    out: "json",
    response: TaskDetailResponseSchema,
  },
  "tasks/list": {
    method: "POST",
    in: "body",
    request: TaskListRequestSchema,
    out: "json",
    response: TaskListResponseSchema,
  },
  "tasks/status": {
    method: "POST",
    in: "body",
    request: UpdateTaskStatusRequestSchema,
    out: "json",
    response: BulkUpdateTasksResponseSchema,
  },
  "tasks/unassign": {
    method: "POST",
    in: "body",
    request: UnassignTaskRequestSchema,
    out: "json",
    response: BulkUpdateTasksResponseSchema,
  },
  "tasks/update": {
    method: "POST",
    in: "body",
    request: UpdateTaskRequestSchema,
    out: "json",
    response: TaskDetailResponseSchema,
  },
  "telegram-gateway/save-token": {
    method: "POST",
    in: "body",
    request: SaveTelegramGatewayTokenRequestSchema,
    out: "json",
    response: TelegramGatewaySettingsResponseSchema,
  },
  "telegram-gateway/set-enabled": {
    method: "POST",
    in: "body",
    request: SetTelegramGatewayEnabledRequestSchema,
    out: "json",
    response: TelegramGatewaySettingsResponseSchema,
  },
  "telegram-gateway/settings": {
    method: "GET",
    in: "none",
    request: z.undefined(),
    out: "json",
    response: TelegramGatewaySettingsResponseSchema,
  },
  "telegram-gateway/test-code": {
    method: "POST",
    in: "body",
    request: SendTelegramGatewayTestCodeRequestSchema,
    out: "json",
    response: TelegramGatewayTestCodeResponseSchema,
  },
  "upload": {
    method: "POST",
    in: "multipart",
    request: z.instanceof(FormData),
    out: "json",
    response: UploadResponseSchema,
  },
  "upload/info": {
    method: "GET",
    in: "query",
    request: UploadInfoRequestSchema,
    out: "json",
    response: UploadResponseSchema,
  },
} as const;
