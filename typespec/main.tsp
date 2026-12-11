// Спека HTTP API Athletica — источник истины для кода сервера и клиентов, см. typespec/README.md.

import "@typespec/http";
import "typespec-fuzz-emitter";
import "./lib/contracts.tsp";

using Http;
using TypeSpec.Fuzz;

@service(#{ title: "Athletica CRM API" })
@route("/api")
namespace Athletica;

/** Бизнес-ошибка: HTTP 400 с кодом и сообщением. */
@error
model BadRequest {
  @statusCode statusCode: 400;
  @bodyRoot body: ErrorResponse;
}

/** Лимит запросов nginx на входе в кабинет и публичных маршрутах аутентификации CRM: HTTP 429 со страницей nginx. */
@error
model TooManyRequests {
  @statusCode statusCode: 429;
  @header contentType: "text/html";
  @body body: string;
}

/** Нет действующего токена: HTTP 401 с текстом, а не `ErrorResponse`. */
@error
model Unauthorized {
  @statusCode statusCode: 401;
  @header contentType: "text/plain";
  @body body: string;
}

@maxLength(2000) scalar ClientNoteText extends string;

@format("uuid") scalar Uuid extends string;

@minLength(1) scalar NonBlankName extends string;

/** Идентификатор часового пояса IANA, например `Europe/Moscow`. */
scalar TimeZoneId extends string;

@minValue(7) @maxValue(90) scalar WidgetHorizon extends int32;

@minValue(1) scalar PositiveInt extends int32;

enum ActivationMode { IMMEDIATE, ON_DATE, ON_FIRST_VISIT }

enum ActivationReason { ON_ISSUE, ON_DATE, ON_DEADLINE, FIRST_VISIT }

scalar ClientId extends Uuid;

model AddClientNoteRequest {
  clientId: ClientId;
  text: ClientNoteText;
}

scalar GroupId extends Uuid;

model AddClientToGroupsRequest {
  clientId: ClientId;
  groupIds: GroupId[];
}

model AddClientsToGroupRequest {
  clientIds: ClientId[];
  groupId: GroupId;
}

enum Currency { RUB, USD, EUR, KZT, BYN, UAH }

model Money {
  minorUnits: int64;
  currency: Currency;
}

model AdjustAdvanceRequest {
  clientId: ClientId;
  amount: Money;
  comment: string;
}

scalar CashAccountId extends Uuid;

model ArchiveCashAccountRequest {
  id: CashAccountId;
  archived: boolean;
}

scalar CashArticleId extends Uuid;

model ArchiveCashArticleRequest {
  id: CashArticleId;
  archived: boolean;
}

model ArchiveClientRequest {
  clientIds: ClientId[];
}

scalar TariffPlanId extends Uuid;

model ArchiveTariffPlanRequest {
  id: TariffPlanId;
  archived: boolean;
}

scalar ChannelIntegrationId extends Uuid;

model AssignChatRequest {
  integrationId: ChannelIntegrationId;
  address: string;
  clientId: ClientId;
}

scalar EmployeeId extends Uuid;

scalar TaskId extends Uuid;

model AssignTaskRequest {
  taskIds: TaskId[];
  assigneeId: EmployeeId;
}

model AssistantBlockClientCreated {
  type: "client_created";
  clientId: ClientId;
}

scalar LocalDate extends plainDate;

enum ContactType { PHONE, EMAIL, TELEGRAM, VK, FACEBOOK }

model ClientContactInput {
  type: ContactType;
  value: string;
  label?: string | null = null;
  isPrimary?: boolean = false;
}

enum Gender { MALE, FEMALE }

@pattern("^[a-z_]+$") scalar CustomFieldKey extends string;

model CustomFieldValueBool {
  type: "bool";
  fieldKey: CustomFieldKey;
  value: boolean;
}

model CustomFieldValueDate {
  type: "date";
  fieldKey: CustomFieldKey;
  value: LocalDate;
}

model CustomFieldValueNumber {
  type: "number";
  fieldKey: CustomFieldKey;
  value: float64;
}

model CustomFieldValueSelect {
  type: "select";
  fieldKey: CustomFieldKey;
  value: string;
}

model CustomFieldValueText {
  type: "text";
  fieldKey: CustomFieldKey;
  value: string;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union CustomFieldValue {
  bool: CustomFieldValueBool,
  date: CustomFieldValueDate,
  number: CustomFieldValueNumber,
  select: CustomFieldValueSelect,
  text: CustomFieldValueText,
}

model AssistantClientPayload {
  name: string;
  gender: Gender;
  birthday?: LocalDate | null = null;
  contacts?: ClientContactInput[] = #[];
  customFields?: CustomFieldValue[] = #[];
  customFieldLabels?: Record<string> = #{};
}

enum AssistantDraftStatus { PENDING: "pending", EXECUTED: "executed", SUPERSEDED: "superseded" }

model AssistantBlockClientDraft {
  type: "client_draft";
  clientId: ClientId;
  payload: AssistantClientPayload;
  status: AssistantDraftStatus;
}

model AssistantBlockImportCompleted {
  type: "import_completed";
  draftId: Uuid;
  created: int32;
}

model AssistantImportCounts {
  total: int32;
  ready: int32;
  exists: int32;
  duplicateInFile: int32;
  possibleDuplicate: int32;
  error: int32;
  warnings: int32;
}

enum AssistantImportRowError { NAME_REQUIRED: "name_required", GENDER_REQUIRED: "gender_required", INVALID_DATE: "invalid_date", INVALID_CONTACT: "invalid_contact", INVALID_FIELD: "invalid_field", FIELD_REQUIRED: "field_required" }

enum AssistantImportRowStatus { READY: "ready", EXISTS: "exists", DUPLICATE_IN_FILE: "duplicate_in_file", POSSIBLE_DUPLICATE: "possible_duplicate", ERROR: "error" }

enum AssistantImportWarning { UNCERTAIN: "uncertain", CONTACT_DROPPED: "contact_dropped", POSSIBLE_DUPLICATE: "possible_duplicate" }

model AssistantImportRow {
  row: int32;
  sheet?: string | null = null;
  photo?: int32 | null = null;
  line: int32;
  status: AssistantImportRowStatus;
  name?: string | null = null;
  client?: AssistantClientPayload | null = null;
  error?: AssistantImportRowError | null = null;
  errorField?: string | null = null;
  warnings?: AssistantImportWarning[] = #[];
  uncertainFields?: string[] = #[];
  existingClientId?: ClientId | null = null;
}

model AssistantBlockImportDraft {
  type: "import_draft";
  draftId: Uuid;
  status: AssistantDraftStatus;
  counts: AssistantImportCounts;
  problems: AssistantImportRow[];
  preview: AssistantImportRow[];
  customFieldLabels?: Record<string> = #{};
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union AssistantBlock {
  client_created: AssistantBlockClientCreated,
  client_draft: AssistantBlockClientDraft,
  import_completed: AssistantBlockImportCompleted,
  import_draft: AssistantBlockImportDraft,
}

model AssistantConfirmRequest {
  clientId: ClientId;
}

model AssistantConfirmResponse {
  clientId: ClientId;
}

enum AssistantMessageRole { USER: "user", ASSISTANT: "assistant" }

enum AssistantMessageStatus { PROCESSING: "processing", COMPLETED: "completed", FAILED: "failed" }

model AssistantMessage {
  id: Uuid;
  role: AssistantMessageRole;
  text: string;
  status: AssistantMessageStatus;
  blocks?: AssistantBlock[] = #[];
  errorCode?: string | null = null;
  attachments?: string[] = #[];
}

model AssistantDialogResponse {
  id: Uuid;
  messages: AssistantMessage[];
}

model AssistantImportConfirmRequest {
  draftId: Uuid;
}

model AssistantImportConfirmResponse {
  created: int32;
}

scalar UploadId extends Uuid;

model AssistantSendRequest {
  dialogId: Uuid;
  text: string;
  attachments?: UploadId[] = #[];
}

model AssistantSettingsRequest {
  enabled: boolean;
  dailyMessageLimit: int32;
}

model AssistantSettingsResponse {
  available: boolean;
  enabled: boolean;
  dailyMessageLimit: int32;
  acceptedMessages: int32;
}

model AssistantStatusResponse {
  available: boolean;
  enabled: boolean;
  permitted: boolean;
}

scalar ClientDocId extends Uuid;

model AttachClientDocRequest {
  docId: ClientDocId;
  clientId: ClientId;
  uploadId: UploadId;
  name: string;
}

model AttachTaskUploadRequest {
  taskId: TaskId;
  uploadId: UploadId;
}

model AttendanceControlSettingsResponse {
  overdueTaskEnabled: boolean;
  overdueTaskDelayMinutes: int32;
}

scalar AttendanceLabelId extends Uuid;

enum AttendanceLabelScope { PRESENT, ABSENT, ANY }

model AttendanceLabelSchema {
  id: AttendanceLabelId;
  name: string;
  scope: AttendanceLabelScope;
  position: int32;
  isArchived: boolean;
}

model AttendanceLabelListResponse {
  labels: AttendanceLabelSchema[];
}

model AttendanceLabelRequest {
  id: AttendanceLabelId;
}

enum AttendancePresence { PRESENT, ABSENT }

scalar SessionId extends Uuid;

model AttendanceMarkSchema {
  sessionId: SessionId;
  presence: AttendancePresence;
  labels: AttendanceLabelSchema[];
}

scalar LocalTime extends plainTime;

model AttendanceSessionSchema {
  id: SessionId;
  date: LocalDate;
  startTime: LocalTime;
}

model AuditLogSubject {
  type: string;
  id: Uuid;
  title: string;
  isAvailable: boolean;
  targetId?: Uuid | null = null;
}

model AuditLogItem {
  id: Uuid;
  userId: Uuid | null;
  username: string;
  actionType: string;
  description: string;
  entityType: string | null;
  entityId: Uuid | null;
  subject: AuditLogSubject | null;
  data: string | null;
  ipAddress: string | null;
  createdAt: string;
}

scalar UserId extends Uuid;

model AuditLogListResponse {
  items: AuditLogItem[];
  total: int64;
  page: int32;
  pageSize: int32;
}

model AuditLogUser {
  id: UserId;
  username: string;
}

model AuditLogUsersResponse {
  items: AuditLogUser[];
}

model AuthBranchesRequest {
  username: string;
  password: string;
}

scalar BranchId extends Uuid;

model BranchDetailResponse {
  id: BranchId;
  name: string;
}

model AuthBranchesResponse {
  branches: BranchDetailResponse[];
}

model OrgInfo {
  name: string;
  balance: Money | null;
  timezone: string;
}

enum UserPermission { CAN_MANAGE_ORG_BALANCE, CAN_VIEW_CLIENT_BALANCE, CAN_ACCEPT_PAYMENTS, CAN_MANAGE_FINANCE, CAN_VIEW_FINANCE, CAN_VIEW_REPORTS, CAN_VIEW_ALL_TASKS, CAN_MANAGE_TASKS, CAN_USE_ASSISTANT, CAN_MANAGE_WIDGETS, CAN_MANAGE_CLIENT_APP, CAN_MANAGE_BUSINESS_PROCESSES }

model AuthMeResponse {
  id: UserId;
  employeeId: EmployeeId;
  username: string;
  name: string;
  avatarId?: UploadId | null = null;
  orgInfo: OrgInfo;
  currentBranch: BranchDetailResponse;
  permissions?: UserPermission[] = #[];
  emailVerificationPending?: boolean = false;
  demo?: boolean = false;
  isOwner?: boolean = false;
}

scalar AuthSessionId extends Uuid;

enum BirthdayWindow { TODAY, TOMORROW, WEEK }

model BlockEmployeeRequest {
  employeeId: EmployeeId;
}

model BranchCreateRequest {
  id: BranchId;
  name: NonBlankName;
}

model BranchListResponse {
  branches: BranchDetailResponse[];
}

model BranchUpdateRequest {
  id: BranchId;
  name: NonBlankName;
}

model BulkUpdateTasksResponse {
  updated: int32;
}

scalar SaleId extends Uuid;

model CancelSaleRequest {
  saleId: SaleId;
  reason: string;
}

enum CashAccountKind { CASH, BANK, ACQUIRING, ONLINE }

model CashAccountSchema {
  id: CashAccountId;
  name: string;
  kind: CashAccountKind;
  branchId: BranchId | null;
  archived: boolean;
  balance: Money;
}

model CashAccountBalancesResponse {
  accounts: CashAccountSchema[];
  total: Money;
}

enum CashDirection { INCOME, EXPENSE }

model CashArticleSchema {
  id: CashArticleId;
  name: string;
  direction: CashDirection;
  parentId: CashArticleId | null;
  isGroup: boolean;
  systemCode: string | null;
  archived: boolean;
}

model CashArticlesResponse {
  articles: CashArticleSchema[];
}

model CashFlowReportRequest {
  from: LocalDate;
  to: LocalDate;
  cashAccountIds?: CashAccountId[] = #[];
}

model CashFlowRow {
  articleId: CashArticleId | null;
  name: string;
  parentId: CashArticleId | null;
  parentName: string | null;
  direction: CashDirection | null;
  kind: string;
  amounts: Money[];
  total: Money;
}

model CashFlowReportResponse {
  months: string[];
  rows: CashFlowRow[];
  opening: Money;
  closing: Money;
  receipts: Money;
  expenses: Money;
}

model PerformedBy {
  id: Uuid;
  name: string;
}

scalar LedgerTransactionId extends Uuid;

enum LedgerKind { SALE, SALE_RETURN, PAYMENT, PAYOUT, ADJUSTMENT, INCOME, EXPENSE, TRANSFER, OPENING, REVERSAL }

model CashJournalEntry {
  id: LedgerTransactionId;
  kind: LedgerKind;
  occurredOn: LocalDate;
  cashAccountId: CashAccountId;
  cashAccountName: string;
  articleId: CashArticleId | null;
  articleName: string | null;
  amount: Money;
  clientId: ClientId | null;
  clientName: string | null;
  saleId: SaleId | null;
  counterparty: string | null;
  comment: string | null;
  performedBy: PerformedBy | null;
  reversed: boolean;
  reversalReason: string | null;
  reversedBy: PerformedBy | null;
  counterCashAccountId?: CashAccountId | null = null;
  counterCashAccountName?: string | null = null;
  canReverse?: boolean = false;
}

model CashJournalRequest {
  from: LocalDate;
  to: LocalDate;
  cashAccountIds?: CashAccountId[] = #[];
  articleIds?: CashArticleId[] = #[];
  kinds?: LedgerKind[] = #[];
  clientId?: ClientId | null = null;
  employeeId?: EmployeeId | null = null;
  includeReversed?: boolean = true;
  limit?: int32 = 50;
  offset?: int32 = 0;
}

model CashJournalResponse {
  entries: CashJournalEntry[];
  count: int32;
  receipts: Money;
  expenses: Money;
}

model CashOperationRequest {
  cashAccountId: CashAccountId;
  articleId: CashArticleId;
  amount: Money;
  occurredOn: LocalDate;
  counterpartyEmployeeId?: EmployeeId | null = null;
  counterpartyText?: string | null = null;
  comment?: string | null = null;
}

model CashPaymentInput {
  cashAccountId: CashAccountId;
  amount: Money;
}

model ChangePasswordRequest {
  oldPassword: string;
  newPassword: string;
}

model ChannelConfigChangeSmsAeroSms {
  type: "sms_aero_sms";
  email: string;
  apiKey: string | null;
  sign: string;
}

model ChannelConfigChangeSmscSms {
  type: "smsc_sms";
  login: string;
  password: string | null;
}

model ChannelConfigChangeTelegramBot {
  type: "telegram_bot";
  botToken: string | null;
}

model ChannelConfigChangeTwilioSms {
  type: "twilio_sms";
  accountSid: string;
  authToken: string | null;
  from: string;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union ChannelConfigChange {
  sms_aero_sms: ChannelConfigChangeSmsAeroSms,
  smsc_sms: ChannelConfigChangeSmscSms,
  telegram_bot: ChannelConfigChangeTelegramBot,
  twilio_sms: ChannelConfigChangeTwilioSms,
}

model ChannelSettingsSchemaSmsAeroSms {
  type: "sms_aero_sms";
  email: string;
  sign: string;
  apiKeyMask: string;
}

model ChannelSettingsSchemaSmscSms {
  type: "smsc_sms";
  login: string;
}

model ChannelSettingsSchemaTelegramBot {
  type: "telegram_bot";
  tokenMask: string;
  botUsername: string;
}

model ChannelSettingsSchemaTwilioSms {
  type: "twilio_sms";
  accountSid: string;
  authTokenMask: string;
  from: string;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union ChannelSettingsSchema {
  sms_aero_sms: ChannelSettingsSchemaSmsAeroSms,
  smsc_sms: ChannelSettingsSchemaSmscSms,
  telegram_bot: ChannelSettingsSchemaTelegramBot,
  twilio_sms: ChannelSettingsSchemaTwilioSms,
}

model ChannelShareSchema {
  url: string;
}

model ChannelIntegrationSchema {
  id: ChannelIntegrationId;
  name: string;
  settings: ChannelSettingsSchema;
  enabled: boolean;
  share: ChannelShareSchema | null;
}

model ChannelListResponse {
  channels: ChannelIntegrationSchema[];
}

enum ChannelProviderSchema { SMSC_SMS: "smsc_sms", SMS_AERO_SMS: "sms_aero_sms", TELEGRAM_BOT: "telegram_bot", TWILIO_SMS: "twilio_sms" }

scalar OrgId extends Uuid;

model ClientAppAbsenceNoticeRequest {
  orgId: OrgId;
  clientId: ClientId;
  sessionId: SessionId;
}

enum ClientAppAccessStatus { NOT_INVITED, INVITED, CONNECTED, NOT_ME, DISABLED }

model ClientAppBalanceEntrySchema {
  id: LedgerTransactionId;
  occurredOn: LocalDate;
  kind: LedgerKind;
  amount: Money;
}

model ClientAppBalanceResponse {
  balance: Money;
  unpaidSessions: int32;
  entries: ClientAppBalanceEntrySchema[];
}

model ClientAppBulkInviteRequest {
  groupIds?: GroupId[] | null = null;
}

model ClientAppBulkInviteResponse {
  invited: int32;
  notified: boolean;
}

scalar Instant extends offsetDateTime;

model ClientAppPhoneAccessSchema {
  phone: string;
  status: ClientAppAccessStatus;
  invitedAt: Instant | null;
  inviteChannel: string | null;
  statusChangedAt: Instant | null;
  lastSeenAt: Instant | null;
  remindAvailableAt: Instant | null;
}

model ClientAppClientAccessResponse {
  enabled: boolean;
  phones: ClientAppPhoneAccessSchema[];
}

model ClientAppClientRequest {
  clientId: ClientId;
}

model ClientAppHomeResponse {
  clientName: string;
  orgName: string;
}

model ClientAppInvitationRequest {
  orgId: OrgId;
}

model ClientAppInvitationSchema {
  orgId: OrgId;
  orgName: string;
  invitedAt: Instant;
  clientCount: int32;
}

model ClientAppInvitationsResponse {
  invitations: ClientAppInvitationSchema[];
}

model ClientAppInvitePreviewResponse {
  ready: int32;
  withoutPhone: int32;
}

model ClientAppInviteResponse {
  notified: boolean;
}

model ClientAppLoginRequest {
  phone: string;
  code?: string | null = null;
  acceptedTermsVersion?: string | null = null;
  callSecret?: string | null = null;
}

model ClientAppMembershipDebitSchema {
  sessionId: SessionId;
  sessionDate: LocalDate;
  groupName: string | null;
}

model ClientAppMembershipFreezeSchema {
  startDate: LocalDate;
  endDate: LocalDate;
}

enum ClientAppMembershipState { INACTIVE, ACTIVE, CLOSED, REVOKED }

scalar MembershipId extends Uuid;

enum EndingSoonReason { BY_DATE, BY_SESSIONS }

model ClientAppMembershipSchema {
  id: MembershipId;
  name: string;
  state: ClientAppMembershipState;
  sessionsTotal: int32 | null;
  sessionsRemaining: int32 | null;
  startDate: LocalDate | null;
  endDate: LocalDate | null;
  activateOn: LocalDate | null;
  endingSoon: EndingSoonReason[];
  ended: boolean;
  freeze: ClientAppMembershipFreezeSchema | null;
  closedOn: LocalDate | null;
  debits: ClientAppMembershipDebitSchema[];
}

model ClientAppMembershipsResponse {
  memberships: ClientAppMembershipSchema[];
}

model ClientAppMovedFromSchema {
  date: LocalDate;
  startTime: LocalTime;
}

model ClientAppPhoneRequest {
  clientId: ClientId;
  phone: string;
}

model ClientAppProfileSchema {
  orgId: OrgId;
  orgName: string;
  clientId: ClientId;
  clientName: string;
}

model ClientAppProfilesResponse {
  profiles: ClientAppProfileSchema[];
  newInvitations: int32;
}

model ClientAppRefreshRequest {
  refreshToken: string;
}

model ClientAppRequestCallRequest {
  phone: string;
}

model ClientAppRequestCallResponse {
  started: boolean;
  retryAfterSeconds: int64;
  callPhone: string | null;
  callPhoneHtml: string | null;
  expiresInSeconds: int64;
  termsVersion: string;
  callSecret: string | null;
}

model ClientAppRequestCodeRequest {
  phone: string;
}

model ClientAppRequestCodeResponse {
  sent: boolean;
  retryAfterSeconds: int64;
  termsVersion: string;
}

enum SessionStatus { SCHEDULED, COMPLETED, CANCELLED }

model ClientAppScheduleSessionSchema {
  sessionId: SessionId;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  groupName: string | null;
  hallName: string;
  coaches: string[];
  status: SessionStatus;
  movedFrom: ClientAppMovedFromSchema | null;
  hasStarted: boolean;
  absenceNoticeAt: Instant | null;
}

model ClientAppScheduleResponse {
  weekStart: LocalDate;
  today: LocalDate;
  sessions: ClientAppScheduleSessionSchema[];
  next: ClientAppScheduleSessionSchema | null;
}

scalar ClientAppSessionId extends Uuid;

model ClientAppSessionSchema {
  id: ClientAppSessionId;
  browser: string | null;
  os: string | null;
  platform: DevicePlatform;
  ip: string | null;
  createdAt: Instant;
  lastSeenAt: Instant;
  current: boolean;
}

model ClientAppSessionsResponse {
  sessions: ClientAppSessionSchema[];
  phone: string;
}

model ClientAppSettingsResponse {
  enabled: boolean;
  loginSuspended: boolean;
}

model ClientAppTerminateSessionRequest {
  sessionId: ClientAppSessionId;
}

model ClientAppTokensResponse {
  accessToken: string;
  refreshToken: string;
}

model ClientAppVisitSchema {
  sessionId: SessionId;
  date: LocalDate;
  startTime: LocalTime;
  groupName: string | null;
  presence: AttendancePresence;
}

model ClientAppVisitsResponse {
  monthStart: LocalDate;
  visits: ClientAppVisitSchema[];
  presentCount: int32;
  planned: LocalDate[];
  today: LocalDate;
}

model ScheduleGroupSchema {
  id: GroupId;
  name: string;
}

model ClientAttendanceItemSchema {
  sessionId: SessionId;
  group: ScheduleGroupSchema;
  date: LocalDate;
  startTime: LocalTime;
  presence: AttendancePresence;
  labels: AttendanceLabelSchema[];
}

model ClientAttendanceResponse {
  items: ClientAttendanceItemSchema[];
}

model ClientCardSectionsResponse {
  tasks: boolean;
  notes: boolean;
  chat: boolean;
  documents: boolean;
}

scalar ClientContactId extends Uuid;

model ClientContactSchema {
  id: ClientContactId;
  type: ContactType;
  value: string;
  label: string | null;
  isPrimary: boolean;
}

model ClientChannelSchema {
  id: ChannelIntegrationId;
  name: string;
  provider: ChannelProviderSchema;
  available: boolean;
  contacts: ClientContactSchema[];
}

model ClientChannelsResponse {
  channels: ClientChannelSchema[];
}

model ClientDebtSchema {
  saleId: SaleId;
  soldOn: LocalDate;
  debt: Money;
}

model ClientDoc {
  id: ClientDocId;
  uploadId: UploadId;
  name: string;
  createdAt: Instant;
}

model ClientGroup {
  id: GroupId;
  name: string;
}

enum ClientState { ACTIVE, ARCHIVED }

scalar LeadSourceId extends Uuid;

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union MedicalCertificateStateSchema {
  expired: MedicalCertificateStateSchemaExpired,
  missing: MedicalCertificateStateSchemaMissing,
  valid: MedicalCertificateStateSchemaValid,
}

model MedicalCertificateStateSchemaExpired {
  type: "expired";
  until: LocalDate;
}

model MedicalCertificateStateSchemaMissing {
  type: "missing";
}

model MedicalCertificateStateSchemaValid {
  type: "valid";
  until: LocalDate;
  expiringSoon: boolean;
}

model UploadResponse {
  id: UploadId;
  url: string;
  originalName: string;
  contentType: string;
  sizeBytes: int64;
}

model MedicalCertificateSchema {
  state: MedicalCertificateStateSchema;
  document?: UploadResponse | null = null;
  pendingDocument?: UploadResponse | null = null;
}

model ClientAppMedicalCertificateResponse {
  certificate: MedicalCertificateSchema | null;
}

model ClientAppDocumentResponse {
  markdown: string;
}

model ClientDetailResponse {
  id: ClientId;
  name: string;
  createdAt: Instant;
  avatarId?: UploadId | null = null;
  birthday?: LocalDate | null = null;
  gender: Gender;
  groups: ClientGroup[];
  balance: Money;
  docs: ClientDoc[];
  leadSourceId?: LeadSourceId | null = null;
  customFields?: CustomFieldValue[] = #[];
  contacts?: ClientContactSchema[] = #[];
  state?: ClientState = ClientState.ACTIVE;
  medicalCertificate?: MedicalCertificateSchema | null = null;
}

model ClientExportRequest {
  fields: string[];
}

model ImportTargetBalance {
  type: "balance";
}

model ImportTargetBirthday {
  type: "birthday";
}

model ImportTargetCustomField {
  type: "custom_field";
  key: CustomFieldKey;
}

model ImportTargetGender {
  type: "gender";
}

model ImportTargetLeadSource {
  type: "lead_source";
}

model ImportTargetName {
  type: "name";
}

model ImportTargetSkip {
  type: "skip";
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union ImportTarget {
  balance: ImportTargetBalance,
  birthday: ImportTargetBirthday,
  custom_field: ImportTargetCustomField,
  gender: ImportTargetGender,
  lead_source: ImportTargetLeadSource,
  name: ImportTargetName,
  skip: ImportTargetSkip,
}

model ColumnMapping {
  sourceColumn: string;
  target: ImportTarget;
}

model LeadSourceActionCreateNew {
  type: "create_new";
  name: NonBlankName;
}

model LeadSourceActionSkip {
  type: "skip";
}

model LeadSourceActionUseExisting {
  type: "use_existing";
  id: LeadSourceId;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union LeadSourceAction {
  create_new: LeadSourceActionCreateNew,
  skip: LeadSourceActionSkip,
  use_existing: LeadSourceActionUseExisting,
}

model ClientImportCommitRequest {
  uploadId: UploadId;
  columnMapping: ColumnMapping[];
  defaultGender: Gender;
  genderMapping?: Record<Gender> = #{};
  leadSourceMapping?: Record<LeadSourceAction> = #{};
  dateFormat?: string | null = null;
  dryRun: boolean;
}

model ClientImportCommitResponseCreatedLeadSource {
  id: LeadSourceId;
  name: string;
}

enum ClientImportCommitResponseStatus { OK, ERROR }

model ClientImportCommitResponseRowResult {
  rowNumber: int32;
  status: ClientImportCommitResponseStatus;
  errors?: string[] = #[];
}

model ClientImportCommitResponse {
  totalRows: int32;
  imported: int32;
  skipped: int32;
  rows: ClientImportCommitResponseRowResult[];
  createdLeadSources?: ClientImportCommitResponseCreatedLeadSource[] = #[];
}

model ClientImportParseRequest {
  uploadId: UploadId;
}

model ClientImportParseResponse {
  originalName: string;
  totalRows: int32;
  columns: string[];
  sampleRows: ((string | null)[])[];
  uniqueValuesPerColumn: Record<string[]>;
}

model ClientLedgerEntry {
  id: LedgerTransactionId;
  kind: LedgerKind;
  occurredOn: LocalDate;
  createdAt: Instant;
  amount: Money;
  balanceAfter: Money;
  fromAdvance: Money;
  performedBy: PerformedBy | null;
  comment: string | null;
  saleId: SaleId | null;
  reversed: boolean;
}

model ClientLedgerRequest {
  clientId: ClientId;
}

model ClientLedgerResponse {
  balance: Money;
  advance: Money;
  debt: Money;
  entries: ClientLedgerEntry[];
  salesWithDebt: ClientDebtSchema[];
}

enum TermPosition { NOT_STARTED, IN_TERM, EXPIRED }

model ClientListMembershipStateActive {
  type: "active";
  startDate: LocalDate;
  endDate: LocalDate;
  termPosition: TermPosition;
  endingSoon: EndingSoonReason[];
  closePending: boolean;
}

model ClientListMembershipStateInactive {
  type: "inactive";
  activationMode: ActivationMode;
  activateOn: LocalDate | null;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union ClientListMembershipState {
  active: ClientListMembershipStateActive,
  inactive: ClientListMembershipStateInactive,
}

model ClientListMembership {
  id: MembershipId;
  name: string;
  sessionsTotal: int32 | null;
  sessionsRemaining: int32 | null;
  state: ClientListMembershipState;
}

model ClientListItem {
  id: ClientId;
  name: string;
  avatarId?: UploadId | null = null;
  birthday?: LocalDate | null = null;
  gender: Gender;
  groups: ClientGroup[];
  balance: Money;
  customFields?: CustomFieldValue[] = #[];
  contacts?: ClientContactSchema[] = #[];
  state?: ClientState = ClientState.ACTIVE;
  memberships: ClientListMembership[];
  unpaidSessions: int32;
  medicalCertificate?: MedicalCertificateStateSchema | null = null;
  medicalCertificatePending?: boolean = false;
}

enum ClientSortField { NAME, BALANCE, BIRTHDAY, NEXT_BIRTHDAY, MEDICAL_CERTIFICATE }

enum SortDirectionSchema { Asc, Desc }

model ClientSort {
  field: ClientSortField;
  direction?: SortDirectionSchema = SortDirectionSchema.Asc;
}

enum MedicalCertificateFilter { MISSING, EXPIRING, EXPIRED, PENDING }

model DateRange {
  from: LocalDate;
  to: LocalDate;
}

model ClientListRequest {
  name?: string | null = null;
  archived?: boolean = false;
  limit?: int32 = 50;
  offset?: int32 = 0;
  sortField?: ClientSortField = ClientSortField.NAME;
  sortDirection?: SortDirectionSchema = SortDirectionSchema.Asc;
  gender?: Gender | null = null;
  hasDebt?: boolean = false;
  noGroup?: boolean = false;
  groupId?: GroupId | null = null;
  birthday?: DateRange | null = null;
  sort?: ClientSort[] | null = null;
  medicalCertificate?: MedicalCertificateFilter | null = null;
}

model ClientListResponse {
  clients: ClientListItem[];
  total: int32;
}

scalar ClientNoteId extends Uuid;

model ClientNoteSchema {
  id: ClientNoteId;
  text: ClientNoteText;
  author: PerformedBy;
  createdAt: Instant;
  updatedAt: Instant | null;
}

model ClientNotesListResponse {
  notes: ClientNoteSchema[];
}

model ClientUnpaidSessionsRequest {
  clientId: ClientId;
}

alias JsonValue = unknown;

model SortStateSchema {
  columnId: string;
  direction: SortDirectionSchema;
}

model SavedViewSchema {
  id: string;
  name: string;
  filterJson: JsonValue;
  sort?: SortStateSchema | null = null;
}

model ClientsDisplaySettings {
  columns?: string[] = #["groups", "memberships", "balance"];
  sort?: SortStateSchema | null = null;
  savedViews?: SavedViewSchema[] = #[];
}

model CloseMembershipRequest {
  membershipId: MembershipId;
}

enum CloseMode { MANUAL, ON_LAST_SESSION }

enum CloseReason { MANUAL, LAST_SESSION, EXPIRY, BUSINESS_PROCESS }

model CompleteSessionRequest {
  sessionId: SessionId;
}

model ConfirmEmailRequest {
  token: string;
}

enum EmailConfirmationStatus { CONFIRMED: "confirmed", ALREADY_CONFIRMED: "already_confirmed" }

model ConfirmEmailResponse {
  status: EmailConfirmationStatus;
}

scalar MessageId extends Uuid;

model MessageSchemaInbound {
  type: "inbound";
  id: MessageId;
  body: string;
  createdAt: string;
  receivedVia: ChannelIntegrationId;
}

enum DeliveryStateSchema { PENDING, SENT, FAILED }

model DeliverySchema {
  channelIntegrationId: ChannelIntegrationId;
  state: DeliveryStateSchema;
  errorMessage: string | null;
}

model MessageSchemaOutbound {
  type: "outbound";
  id: MessageId;
  body: string;
  createdAt: string;
  authorEmployeeId: EmployeeId | null;
  deliveries: DeliverySchema[];
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union MessageSchema {
  inbound: MessageSchemaInbound,
  outbound: MessageSchemaOutbound,
}

model ConversationResponse {
  clientId: ClientId;
  messages: MessageSchema[];
}

model CreateAttendanceLabelRequest {
  id: AttendanceLabelId;
  name: string;
  scope: AttendanceLabelScope;
}

model NewChannelConfigSmsAeroSms {
  type: "sms_aero_sms";
  email: string;
  apiKey: string;
  sign: string;
}

model NewChannelConfigSmscSms {
  type: "smsc_sms";
  login: string;
  password: string;
}

model NewChannelConfigTelegramBot {
  type: "telegram_bot";
  botToken: string;
}

model NewChannelConfigTwilioSms {
  type: "twilio_sms";
  accountSid: string;
  authToken: string;
  from: string;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union NewChannelConfig {
  sms_aero_sms: NewChannelConfigSmsAeroSms,
  smsc_sms: NewChannelConfigSmscSms,
  telegram_bot: NewChannelConfigTelegramBot,
  twilio_sms: NewChannelConfigTwilioSms,
}

model CreateChannelIntegrationRequest {
  id: ChannelIntegrationId;
  name: NonBlankName;
  config: NewChannelConfig;
}

model CreateClientRequest {
  id: ClientId;
  name: NonBlankName;
  avatarId?: UploadId | null = null;
  birthday?: LocalDate | null = null;
  gender: Gender;
  leadSourceId?: LeadSourceId | null = null;
  customFields?: CustomFieldValue[] = #[];
  contacts?: ClientContactInput[] = #[];
}

scalar DisciplineId extends Uuid;

model CreateDisciplineRequest {
  id: DisciplineId;
  name: NonBlankName;
}

model CreateEmployeeRequest {
  id: EmployeeId;
  name: NonBlankName;
  phoneNo?: string | null = null;
  email?: string | null = null;
  avatarId?: UploadId | null = null;
  roleIds?: Uuid[] = #[];
  grantedPermissions?: UserPermission[] = #[];
  revokedPermissions?: UserPermission[] = #[];
  allBranchesAccess?: boolean = true;
  branchIds?: BranchId[] = #[];
}

scalar HallId extends Uuid;

model CreateHallRequest {
  id: HallId;
  name: NonBlankName;
}

model CreateLeadSourceRequest {
  id: LeadSourceId;
  name: NonBlankName;
  description?: string = "";
}

model CreateRoleRequest {
  id: Uuid;
  name: NonBlankName;
  permissions: UserPermission[];
}

model PaymentInput {
  cash?: CashPaymentInput[] = #[];
  fromAdvance?: Money | null = null;
}

model SaleItemInput {
  name: string;
  quantity: int32;
  unitPrice: Money;
}

model CreateSaleRequest {
  id: SaleId;
  clientId: ClientId;
  soldOn: LocalDate;
  items: SaleItemInput[];
  payment?: PaymentInput | null = null;
}

scalar ScheduleWidgetId extends Uuid;

model CreateScheduleWidgetRequest {
  id: ScheduleWidgetId;
  name: NonBlankName;
  enabled?: boolean = true;
  horizon?: WidgetHorizon = 30;
  showCoaches?: boolean = false;
  showHall?: boolean = true;
  showDisciplines?: boolean = true;
  excludedGroupIds?: GroupId[] = #[];
}

model CreateSessionRequest {
  id: SessionId;
  groupId: GroupId;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hallId: HallId;
  employeeIds: EmployeeId[];
  notes?: string | null = null;
}

enum DurationUnit { DAYS, MONTHS }

model CreateTariffPlanRequest {
  id: TariffPlanId;
  name: NonBlankName;
  sessions: PositiveInt | null;
  durationValue: PositiveInt;
  durationUnit: DurationUnit;
  price: Money;
}

model CreateTaskRequest {
  id: TaskId;
  title: NonBlankName;
  description: string;
  clientId: ClientId | null;
  dueDate: Instant | null;
  dueDateEnd: Instant | null;
  assigneeId?: EmployeeId | null = null;
}

model CustomFieldDefinitionBoolean {
  fieldType: "boolean";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
}

model CustomFieldDefinitionDate {
  fieldType: "date";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
}

model CustomFieldDefinitionEmail {
  fieldType: "email";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
}

model CustomFieldDefinitionNumber {
  fieldType: "number";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
  minValue?: int64 | null = null;
  maxValue?: int64 | null = null;
}

model CustomFieldDefinitionPhone {
  fieldType: "phone";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
}

model CustomFieldDefinitionSelect {
  fieldType: "select";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
  options?: string[] = #[];
}

model CustomFieldDefinitionText {
  fieldType: "text";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
  minLength?: int32 | null = null;
  maxLength?: int32 | null = null;
}

model CustomFieldDefinitionUrl {
  fieldType: "url";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean = false;
  isSearchable?: boolean = false;
  isSortable?: boolean = false;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "fieldType" })
union CustomFieldDefinition {
  boolean: CustomFieldDefinitionBoolean,
  date: CustomFieldDefinitionDate,
  email: CustomFieldDefinitionEmail,
  number: CustomFieldDefinitionNumber,
  phone: CustomFieldDefinitionPhone,
  select: CustomFieldDefinitionSelect,
  text: CustomFieldDefinitionText,
  url: CustomFieldDefinitionUrl,
}

scalar DashboardWidgetId extends Uuid;

model DashboardWidgetBirthdays {
  type: "birthdays";
  id: DashboardWidgetId;
  title?: string | null = null;
  window?: BirthdayWindow = BirthdayWindow.TODAY;
  limit?: int32 = 10;
}

model DashboardWidgetDebtors {
  type: "debtors";
  id: DashboardWidgetId;
  title?: string | null = null;
  limit?: int32 = 10;
}

model DashboardWidgetSessions {
  type: "sessions";
  id: DashboardWidgetId;
  title?: string | null = null;
}

model DashboardWidgetUnclosedSessions {
  type: "unclosedSessions";
  id: DashboardWidgetId;
  title?: string | null = null;
  limit?: int32 = 10;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union DashboardWidget {
  birthdays: DashboardWidgetBirthdays,
  debtors: DashboardWidgetDebtors,
  sessions: DashboardWidgetSessions,
  unclosedSessions: DashboardWidgetUnclosedSessions,
}

model DashboardSettings {
  widgets?: DashboardWidget[] = #[];
  layout?: DashboardWidgetId[] = #[];
}

enum DayOfWeek { MONDAY, TUESDAY, WEDNESDAY, THURSDAY, FRIDAY, SATURDAY, SUNDAY }

model DebitFreezeSchema {
  endDate: LocalDate;
  reason: string;
}

model DebitMembershipSchema {
  id: MembershipId;
  name: string;
  sessionsRemaining: int32 | null;
  sessionsTotal: int32 | null;
}

model DeleteBranchRequest {
  ids: BranchId[];
}

model DeleteChannelIntegrationRequest {
  id: ChannelIntegrationId;
}

model DeleteClientDocRequest {
  clientId: ClientId;
  docId: ClientDocId;
}

model DeleteClientNoteRequest {
  noteId: ClientNoteId;
}

model DeleteDisciplineRequest {
  ids: DisciplineId[];
}

model DeleteHallRequest {
  ids: HallId[];
}

model DeleteLeadSourceRequest {
  ids: LeadSourceId[];
}

model DetachTaskUploadRequest {
  taskId: TaskId;
  uploadId: UploadId;
}

enum DevicePlatform { MACOS, WINDOWS, LINUX, IOS, ANDROID, OTHER }

model DisciplineDetailResponse {
  id: DisciplineId;
  name: string;
}

model DisciplineListResponse {
  disciplines: DisciplineDetailResponse[];
}

model EmployeesDisplaySettings {
  columns?: string[] = #[];
  sort?: SortStateSchema | null = null;
  savedViews?: SavedViewSchema[] = #[];
}

model GroupsDisplaySettings {
  columns?: string[] = #[];
  sort?: SortStateSchema | null = null;
  savedViews?: SavedViewSchema[] = #[];
}

model TasksDisplaySettings {
  columns?: string[] = #[];
  sort?: SortStateSchema | null = null;
  savedViews?: SavedViewSchema[] = #[];
}

model DisplaySettings {
  clients?: ClientsDisplaySettings = #{};
  groups?: GroupsDisplaySettings = #{};
  employees?: EmployeesDisplaySettings = #{};
  tasks?: TasksDisplaySettings = #{};
  dashboard?: DashboardSettings = #{};
}

model EditClientNoteRequest {
  noteId: ClientNoteId;
  text: ClientNoteText;
}

model EditClientRequest {
  id: ClientId;
  name: NonBlankName;
  avatarId?: UploadId | null = null;
  birthday?: LocalDate | null = null;
  gender: Gender;
  leadSourceId?: LeadSourceId | null = null;
  customFields?: CustomFieldValue[] = #[];
  contacts?: ClientContactInput[] = #[];
}

model EditGroupRequest {
  id: GroupId;
  name: NonBlankName;
  disciplineIds?: DisciplineId[] = #[];
  employeeIds?: EmployeeId[] = #[];
  shownInWidgets: boolean;
}

model EditScheduleWidgetRequest {
  id: ScheduleWidgetId;
  name: NonBlankName;
  enabled: boolean;
  horizon: WidgetHorizon;
  showCoaches: boolean;
  showHall: boolean;
  showDisciplines: boolean;
  excludedGroupIds: GroupId[];
}

enum EmployeeAccessStatus { NO_ACCESS, INVITED, ACTIVE, BLOCKED }

model EmployeeRole {
  id: Uuid;
  name: string;
}

model EmployeeDetailResponse {
  id: EmployeeId;
  name: string;
  avatarId?: UploadId | null = null;
  isOwner: boolean;
  status: EmployeeAccessStatus;
  lastSeenAt?: Instant | null = null;
  online?: boolean = false;
  joinedAt: Instant;
  roles: EmployeeRole[];
  phoneNo?: string | null = null;
  email?: string | null = null;
  grantedPermissions?: UserPermission[] = #[];
  revokedPermissions?: UserPermission[] = #[];
  allBranchesAccess?: boolean = true;
  branchIds?: BranchId[] = #[];
}

model EmployeeListItem {
  id: EmployeeId;
  name: string;
  avatarId?: UploadId | null = null;
  isOwner: boolean;
  status: EmployeeAccessStatus;
  lastSeenAt?: Instant | null = null;
  online?: boolean = false;
  joinedAt: Instant;
  roles: EmployeeRole[];
  phoneNo?: string | null = null;
  email?: string | null = null;
}

model EmployeeListResponse {
  employees: EmployeeListItem[];
  total: int32;
}

model FieldError {
  name: string;
  error: string;
}

model ConfirmMedicalCertificateRequest {
  clientId: ClientId;
  validUntil: LocalDate;
}

model ErrorResponse {
  code: string;
  message: string;
  fields?: FieldError[] | null = null;
}

model ExtendMembershipRequest {
  membershipId: MembershipId;
  endDate: LocalDate;
  reason: string;
}

model ForgotPasswordRequest {
  email: string;
}

model FreezeMembershipRequest {
  membershipId: MembershipId;
  startDate: LocalDate;
  endDate: LocalDate;
  reason: string;
}

enum FreezeStatus { SCHEDULED, ACTIVE }

model GroupAttendanceRowSchema {
  clientId: ClientId;
  name: string;
  presentCount: int32;
  absentCount: int32;
  marks: AttendanceMarkSchema[];
}

model GroupAttendanceResponse {
  sessions: AttendanceSessionSchema[];
  participants: GroupAttendanceRowSchema[];
}

enum GroupClientAttention { DEBT, NO_MEMBERSHIP, MEMBERSHIP_ENDING }

model GroupCreateRequest {
  id: GroupId;
  name: NonBlankName;
  disciplineIds?: DisciplineId[] = #[];
  employeeIds?: EmployeeId[] = #[];
  shownInWidgets?: boolean = true;
}

model GroupDiscipline {
  id: DisciplineId;
  name: string;
}

model GroupEmployee {
  id: EmployeeId;
  name: string;
  avatarId?: UploadId | null = null;
}

model Validity {
  from: LocalDate;
  to?: LocalDate | null = null;
}

model ScheduleSlot {
  dayOfWeek: DayOfWeek;
  startAt: LocalTime;
  endAt: LocalTime;
  hallId: HallId;
  hallName?: string | null = null;
  validity?: Validity | null = null;
}

model GroupDetailResponse {
  id: GroupId;
  name: string;
  schedule: ScheduleSlot[];
  scheduleChangeAt?: LocalDate | null = null;
  disciplines?: GroupDiscipline[] = #[];
  employees?: GroupEmployee[] = #[];
  shownInWidgets?: boolean = true;
}

model GroupListItem {
  id: GroupId;
  name: string;
  schedule: ScheduleSlot[];
  scheduleChangeAt?: LocalDate | null = null;
  employees: GroupEmployee[];
}

model GroupListRequest {
  name?: string | null = null;
  disciplineIds?: DisciplineId[] = #[];
  employeeIds?: EmployeeId[] = #[];
}

model GroupListResponse {
  groups: GroupListItem[];
  total: int32;
}

model GroupRosterMembership {
  id: MembershipId;
  name: string;
  activated: boolean;
  sessionsTotal: int32 | null;
  sessionsRemaining: int32 | null;
  endDate: LocalDate | null;
  endingSoon: EndingSoonReason[];
  closePending: boolean;
}

model GroupRosterClient {
  id: ClientId;
  name: string;
  avatarId: UploadId | null;
  membership: GroupRosterMembership | null;
  hasNextMembership: boolean;
  unpaidSessions: int32;
  canRepay: boolean;
  balance: Money;
  attention: GroupClientAttention | null;
}

model GroupRosterResponse {
  clients: GroupRosterClient[];
}

model GroupSelectItem {
  id: GroupId;
  name: string;
}

model GroupSessionAttendanceSchema {
  present: int32;
  total: int32;
}

model ScheduleCoachSchema {
  id: EmployeeId;
  name: string;
}

model ScheduleHallSchema {
  id: HallId;
  name: string;
}

model GroupSessionSchema {
  id: SessionId;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hall: ScheduleHallSchema;
  coaches: ScheduleCoachSchema[];
  coachesOverridden: boolean;
  status: SessionStatus;
  rescheduledFrom: LocalDate | null;
  isManual: boolean;
  attendance: GroupSessionAttendanceSchema | null;
}

model GroupSessionsResponse {
  sessions: GroupSessionSchema[];
  last: GroupSessionSchema | null;
  next: GroupSessionSchema | null;
}

model HallDetailResponse {
  id: HallId;
  name: string;
}

model HallListResponse {
  halls: HallDetailResponse[];
}

scalar InboundReceiptId extends Uuid;

model InboxCounterResponse {
  count: int32;
}

enum InboxFilterSchema { ALL, UNREAD, UNRESOLVED }

enum InboxMessageDirectionSchema { INBOUND, OUTBOUND }

model InboxItemSchemaClient {
  type: "client";
  clientId: ClientId;
  clientName: string;
  lastMessageBody: string;
  lastMessageAt: string;
  lastMessageDirection: InboxMessageDirectionSchema;
  unreadCount: int32;
}

model InboxItemSchemaUnresolved {
  type: "unresolved";
  integrationId: ChannelIntegrationId;
  channelName: string;
  address: string;
  displayName: string;
  username: string | null;
  phone: string | null;
  unresolvedCount: int32;
  lastMessageBody: string;
  lastMessageAt: string;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union InboxItemSchema {
  client: InboxItemSchemaClient,
  unresolved: InboxItemSchemaUnresolved,
}

model InboxListResponse {
  items: InboxItemSchema[];
  total: int32;
}

model InitiatePaymentRequest {
  amount: int64;
  description: string;
}

model IssueMembershipRequest {
  id: MembershipId;
  clientId: ClientId;
  tariffPlanId: TariffPlanId | null;
  name: string;
  sessions: PositiveInt | null;
  groupIds: GroupId[];
  durationValue: PositiveInt;
  durationUnit: DurationUnit;
  price: Money;
  activationMode: ActivationMode;
  activateOn?: LocalDate | null = null;
  activationDeadline?: LocalDate | null = null;
  closeMode: CloseMode;
  payment?: PaymentInput | null = null;
}

model JournalAbsenceNoticeSchema {
  phone: string;
  createdAt: Instant;
}

model JournalParticipantRequest {
  sessionId: SessionId;
  clientId: ClientId;
}

enum ParticipationKind { REGULAR, ONE_TIME }

model JournalParticipantSchema {
  clientId: ClientId;
  name: string;
  kind: ParticipationKind;
  presence: AttendancePresence | null;
  labels: AttendanceLabelSchema[];
  absenceNotice: JournalAbsenceNoticeSchema | null;
}

model LeadSourceDetailResponse {
  id: LeadSourceId;
  name: string;
  description: string;
}

model LeadSourceListResponse {
  leadSources: LeadSourceDetailResponse[];
}

model LoginRequest {
  username: string;
  password: string;
  branchId: BranchId;
}

model LoginResponse {
  accessToken: string;
  refreshToken: string;
}

model MarkAttendanceRequest {
  sessionId: SessionId;
  clientId: ClientId;
  presence: AttendancePresence | null;
  labelIds?: AttendanceLabelId[] = #[];
}

model MarkConversationReadRequest {
  clientId: ClientId;
  upTo: string;
}

model MarkNotificationsReadRequest {
  ids: Uuid[];
}

model MedicalCertificateClientRequest {
  clientId: ClientId;
}

model MedicalCertificateSettingsResponse {
  enabled: boolean;
}

model MarkRemainingAbsentRequest {
  sessionId: SessionId;
  labelId: AttendanceLabelId;
}

model MembershipEventSchemaActivated {
  type: "activated";
  reason: ActivationReason;
  startDate: LocalDate;
  endDate: LocalDate;
}

model MembershipEventSchemaCloseNotified {
  type: "close_notified";
}

model MembershipEventSchemaClosed {
  type: "closed";
  reason: CloseReason;
  closedOn: LocalDate;
}

model MembershipEventSchemaDebitReversed {
  type: "debit_reversed";
  sessionId: SessionId;
  sessionDate: LocalDate;
}

model MembershipEventSchemaDebited {
  type: "debited";
  sessionId: SessionId;
  sessionDate: LocalDate;
  debtRepayment: boolean;
}

model MembershipEventSchemaExtended {
  type: "extended";
  previousEndDate: LocalDate;
  endDate: LocalDate;
  reason: string;
}

model MembershipEventSchemaFrozen {
  type: "frozen";
  startDate: LocalDate;
  endDate: LocalDate;
  reason: string;
  membershipEndDate: LocalDate;
}

model MembershipEventSchemaIssued {
  type: "issued";
  activationMode: ActivationMode;
  activateOn: LocalDate | null;
  activationDeadline: LocalDate | null;
  closeMode: CloseMode;
}

model MembershipEventSchemaRevoked {
  type: "revoked";
}

enum UnfreezeReason { CANCELLED, MANUAL, VISIT, EXPIRED }

model MembershipEventSchemaUnfrozen {
  type: "unfrozen";
  reason: UnfreezeReason;
  startDate: LocalDate;
  endDate: LocalDate;
  membershipEndDate: LocalDate;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union MembershipEventSchema {
  activated: MembershipEventSchemaActivated,
  close_notified: MembershipEventSchemaCloseNotified,
  closed: MembershipEventSchemaClosed,
  debit_reversed: MembershipEventSchemaDebitReversed,
  debited: MembershipEventSchemaDebited,
  extended: MembershipEventSchemaExtended,
  frozen: MembershipEventSchemaFrozen,
  issued: MembershipEventSchemaIssued,
  revoked: MembershipEventSchemaRevoked,
  unfrozen: MembershipEventSchemaUnfrozen,
}

model MembershipFreezeSchema {
  startDate: LocalDate;
  endDate: LocalDate;
  reason: string;
  frozenBy: EmployeeId | null;
  status: FreezeStatus;
}

model MembershipGroupSchema {
  id: GroupId;
  name: string;
}

model MembershipHistoryBusinessProcess {
  runId: BusinessProcessRunId;
  stepId: BusinessProcessStepId;
}

model MembershipHistoryEntrySchema {
  id: Uuid;
  occurredAt: Instant;
  actorId: EmployeeId | null;
  actorName: string | null;
  event: MembershipEventSchema;
  /** Связанный запуск и шаг доступны сотруднику с правом управления бизнес-процессами. */
  businessProcess: MembershipHistoryBusinessProcess | null;
}

model MembershipHistoryRequest {
  membershipId: MembershipId;
}

model MembershipHistoryResponse {
  entries: MembershipHistoryEntrySchema[];
}

model MembershipListRequest {
  clientId: ClientId;
}

enum SalePaymentState { UNPAID, PARTIAL, PAID }

model MembershipSaleSchema {
  saleId: SaleId;
  paid: Money;
  debt: Money;
  paymentState: SalePaymentState;
}

model MembershipStateSchemaActive {
  type: "active";
  startDate: LocalDate;
  endDate: LocalDate;
  termPosition: TermPosition;
  endingSoon: EndingSoonReason[];
  closePending: boolean;
  freeze: MembershipFreezeSchema | null;
}

model MembershipStateSchemaClosed {
  type: "closed";
  startDate: LocalDate;
  endDate: LocalDate;
  closedOn: LocalDate;
  reason: CloseReason;
}

model MembershipStateSchemaInactive {
  type: "inactive";
  activateOn: LocalDate | null;
}

model MembershipStateSchemaRevoked {
  type: "revoked";
  startDate: LocalDate | null;
  endDate: LocalDate | null;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union MembershipStateSchema {
  active: MembershipStateSchemaActive,
  closed: MembershipStateSchemaClosed,
  inactive: MembershipStateSchemaInactive,
  revoked: MembershipStateSchemaRevoked,
}

model MembershipSchema {
  id: MembershipId;
  name: string;
  tariffPlanId: TariffPlanId | null;
  sessionsTotal: int32 | null;
  sessionsRemaining: int32 | null;
  durationValue: int32;
  durationUnit: DurationUnit;
  price: Money;
  activationMode: ActivationMode;
  activationDeadline: LocalDate | null;
  closeMode: CloseMode;
  issuedOn: LocalDate;
  groups: MembershipGroupSchema[];
  state: MembershipStateSchema;
  sale: MembershipSaleSchema;
}

model MembershipListResponse {
  memberships: MembershipSchema[];
}

model NotificationSubjectSchemaClient {
  type: "client";
  id: ClientId;
}

model NotificationSubjectSchemaGroup {
  type: "group";
  id: GroupId;
}

scalar BusinessProcessRunId extends Uuid;

scalar BusinessProcessId extends Uuid;
scalar BusinessProcessVersionId extends Uuid;
scalar BusinessProcessNodeId extends Uuid;
scalar BusinessProcessStepId extends Uuid;
scalar BusinessProcessFailureId extends Uuid;
scalar NotificationId extends Uuid;
scalar OrgEmailId extends Uuid;

enum BusinessProcessEventType { MembershipExpired }

enum BusinessProcessNodeType {
  start, condition, membership_close, membership_extend, task_create, notification_send, email_send, end,
}

enum BusinessProcessComparisonField {
  membership_state, term_position, remaining_sessions, unlimited, freeze_state,
  issuer_present, issuer_available, client_email_present,
}

enum BusinessProcessComparisonOperator { eq, ne, lt, le, gt, ge }

enum BusinessProcessComparisonValueType { boolean, number, membership_state, term_position, freeze_state }

enum BusinessProcessMembershipState { INACTIVE, ACTIVE, CLOSED, REVOKED }

enum BusinessProcessFreezeState { NONE, SCHEDULED, ACTIVE, EXPIRED }

enum BusinessProcessTextField { client_name, membership_name, remaining_sessions, membership_end_date }

enum BusinessProcessTaskAssigneeType { unassigned, employee, issuer }

enum BusinessProcessNotificationRecipientType { employee, issuer }

enum BusinessProcessEmailRecipientType { client_primary_email, employee, issuer }

model BusinessProcessComparisonValueBoolean {
  type: "boolean";
  value: boolean;
}

model BusinessProcessComparisonValueNumber {
  type: "number";
  value: uint32;
}

model BusinessProcessComparisonValueMembershipState {
  type: "membership_state";
  value: BusinessProcessMembershipState;
}

model BusinessProcessComparisonValueTermPosition {
  type: "term_position";
  value: TermPosition;
}

model BusinessProcessComparisonValueFreezeState {
  type: "freeze_state";
  value: BusinessProcessFreezeState;
}

/** Типизированное значение сравнения. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessComparisonValue {
  boolean: BusinessProcessComparisonValueBoolean,
  number: BusinessProcessComparisonValueNumber,
  membership_state: BusinessProcessComparisonValueMembershipState,
  term_position: BusinessProcessComparisonValueTermPosition,
  freeze_state: BusinessProcessComparisonValueFreezeState,
}

model BusinessProcessTextFragmentText {
  type: "text";
  text: string;
}

model BusinessProcessTextFragmentField {
  type: "field";
  field: BusinessProcessTextField;
}

/** Фрагмент шаблона текста. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessTextFragment {
  text: BusinessProcessTextFragmentText,
  field: BusinessProcessTextFragmentField,
}

model BusinessProcessDraftComparison {
  field?: BusinessProcessComparisonField | null;
  operator?: BusinessProcessComparisonOperator | null;
  value?: BusinessProcessComparisonValue | null;
}

model BusinessProcessDraftConditionAll {
  type: "all";
  conditions: BusinessProcessDraftCondition[];
}

model BusinessProcessDraftConditionAny {
  type: "any";
  conditions: BusinessProcessDraftCondition[];
}

model BusinessProcessDraftConditionCompare {
  type: "compare";
  comparison: BusinessProcessDraftComparison;
}

/** Условие шлюза в черновике. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessDraftCondition {
  all: BusinessProcessDraftConditionAll,
  any: BusinessProcessDraftConditionAny,
  compare: BusinessProcessDraftConditionCompare,
}

model BusinessProcessDraftTaskAssigneeUnassigned {
  type: "unassigned";
}

model BusinessProcessDraftTaskAssigneeEmployee {
  type: "employee";
  employeeId?: EmployeeId | null;
}

model BusinessProcessDraftTaskAssigneeIssuer {
  type: "issuer";
}

/** Настройка исполнителя задачи. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessDraftTaskAssignee {
  unassigned: BusinessProcessDraftTaskAssigneeUnassigned,
  employee: BusinessProcessDraftTaskAssigneeEmployee,
  issuer: BusinessProcessDraftTaskAssigneeIssuer,
}

model BusinessProcessDraftNotificationRecipientEmployee {
  type: "employee";
  employeeId?: EmployeeId | null;
}

model BusinessProcessDraftNotificationRecipientIssuer {
  type: "issuer";
}

/** Получатель внутреннего уведомления. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessDraftNotificationRecipient {
  employee: BusinessProcessDraftNotificationRecipientEmployee,
  issuer: BusinessProcessDraftNotificationRecipientIssuer,
}

model BusinessProcessDraftEmailRecipientClientPrimaryEmail {
  type: "client_primary_email";
}

model BusinessProcessDraftEmailRecipientEmployee {
  type: "employee";
  employeeId?: EmployeeId | null;
}

model BusinessProcessDraftEmailRecipientIssuer {
  type: "issuer";
}

/** Получатель письма. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessDraftEmailRecipient {
  client_primary_email: BusinessProcessDraftEmailRecipientClientPrimaryEmail,
  employee: BusinessProcessDraftEmailRecipientEmployee,
  issuer: BusinessProcessDraftEmailRecipientIssuer,
}

model BusinessProcessDraftNodeStart {
  type: "start";
  id: BusinessProcessNodeId;
  next?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeCondition {
  type: "condition";
  id: BusinessProcessNodeId;
  condition?: BusinessProcessDraftCondition | null;
  onTrue?: BusinessProcessNodeId | null;
  onFalse?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeMembershipClose {
  type: "membership_close";
  id: BusinessProcessNodeId;
  next?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeMembershipExtend {
  type: "membership_extend";
  id: BusinessProcessNodeId;
  days?: PositiveInt | null;
  reason?: BusinessProcessTextFragment[] | null;
  next?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeTaskCreate {
  type: "task_create";
  id: BusinessProcessNodeId;
  title?: BusinessProcessTextFragment[] | null;
  description?: BusinessProcessTextFragment[] | null;
  dueInDays?: uint32 | null;
  assignee?: BusinessProcessDraftTaskAssignee | null;
  next?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeNotificationSend {
  type: "notification_send";
  id: BusinessProcessNodeId;
  recipient?: BusinessProcessDraftNotificationRecipient | null;
  title?: BusinessProcessTextFragment[] | null;
  text?: BusinessProcessTextFragment[] | null;
  next?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeEmailSend {
  type: "email_send";
  id: BusinessProcessNodeId;
  recipient?: BusinessProcessDraftEmailRecipient | null;
  subject?: BusinessProcessTextFragment[] | null;
  text?: BusinessProcessTextFragment[] | null;
  next?: BusinessProcessNodeId | null;
}

model BusinessProcessDraftNodeEnd {
  type: "end";
  id: BusinessProcessNodeId;
}

/** Узел редактируемого графа с незавершёнными настройками. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessDraftNode {
  start: BusinessProcessDraftNodeStart,
  condition: BusinessProcessDraftNodeCondition,
  membership_close: BusinessProcessDraftNodeMembershipClose,
  membership_extend: BusinessProcessDraftNodeMembershipExtend,
  task_create: BusinessProcessDraftNodeTaskCreate,
  notification_send: BusinessProcessDraftNodeNotificationSend,
  email_send: BusinessProcessDraftNodeEmailSend,
  end: BusinessProcessDraftNodeEnd,
}

/** Редактируемое определение процесса. */

model BusinessProcessDraftDefinition {
  schemaVersion: 1;
  eventType: BusinessProcessEventType;
  startNodeId?: BusinessProcessNodeId | null;
  nodes: BusinessProcessDraftNode[];
}

model BusinessProcessPublishedComparison {
  field: BusinessProcessComparisonField;
  operator: BusinessProcessComparisonOperator;
  value: BusinessProcessComparisonValue;
}

model BusinessProcessPublishedConditionAll {
  type: "all";
  conditions: BusinessProcessPublishedCondition[];
}

model BusinessProcessPublishedConditionAny {
  type: "any";
  conditions: BusinessProcessPublishedCondition[];
}

model BusinessProcessPublishedConditionCompare {
  type: "compare";
  comparison: BusinessProcessPublishedComparison;
}

/** Условие шлюза в опубликованном графе. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessPublishedCondition {
  all: BusinessProcessPublishedConditionAll,
  any: BusinessProcessPublishedConditionAny,
  compare: BusinessProcessPublishedConditionCompare,
}

model BusinessProcessPublishedTaskAssigneeUnassigned {
  type: "unassigned";
}

model BusinessProcessPublishedTaskAssigneeEmployee {
  type: "employee";
  employeeId: EmployeeId;
}

model BusinessProcessPublishedTaskAssigneeIssuer {
  type: "issuer";
}

/** Настройка исполнителя задачи. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessPublishedTaskAssignee {
  unassigned: BusinessProcessPublishedTaskAssigneeUnassigned,
  employee: BusinessProcessPublishedTaskAssigneeEmployee,
  issuer: BusinessProcessPublishedTaskAssigneeIssuer,
}

model BusinessProcessPublishedNotificationRecipientEmployee {
  type: "employee";
  employeeId: EmployeeId;
}

model BusinessProcessPublishedNotificationRecipientIssuer {
  type: "issuer";
}

/** Получатель внутреннего уведомления. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessPublishedNotificationRecipient {
  employee: BusinessProcessPublishedNotificationRecipientEmployee,
  issuer: BusinessProcessPublishedNotificationRecipientIssuer,
}

model BusinessProcessPublishedEmailRecipientClientPrimaryEmail {
  type: "client_primary_email";
}

model BusinessProcessPublishedEmailRecipientEmployee {
  type: "employee";
  employeeId: EmployeeId;
}

model BusinessProcessPublishedEmailRecipientIssuer {
  type: "issuer";
}

/** Получатель письма. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessPublishedEmailRecipient {
  client_primary_email: BusinessProcessPublishedEmailRecipientClientPrimaryEmail,
  employee: BusinessProcessPublishedEmailRecipientEmployee,
  issuer: BusinessProcessPublishedEmailRecipientIssuer,
}

model BusinessProcessPublishedNodeStart {
  type: "start";
  id: BusinessProcessNodeId;
  next: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeCondition {
  type: "condition";
  id: BusinessProcessNodeId;
  condition: BusinessProcessPublishedCondition;
  onTrue: BusinessProcessNodeId;
  onFalse: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeMembershipClose {
  type: "membership_close";
  id: BusinessProcessNodeId;
  next: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeMembershipExtend {
  type: "membership_extend";
  id: BusinessProcessNodeId;
  days: PositiveInt;
  reason: BusinessProcessTextFragment[];
  next: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeTaskCreate {
  type: "task_create";
  id: BusinessProcessNodeId;
  title: BusinessProcessTextFragment[];
  description: BusinessProcessTextFragment[];
  dueInDays: uint32 | null;
  assignee: BusinessProcessPublishedTaskAssignee;
  next: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeNotificationSend {
  type: "notification_send";
  id: BusinessProcessNodeId;
  recipient: BusinessProcessPublishedNotificationRecipient;
  title: BusinessProcessTextFragment[];
  text: BusinessProcessTextFragment[];
  next: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeEmailSend {
  type: "email_send";
  id: BusinessProcessNodeId;
  recipient: BusinessProcessPublishedEmailRecipient;
  subject: BusinessProcessTextFragment[];
  text: BusinessProcessTextFragment[];
  next: BusinessProcessNodeId;
}

model BusinessProcessPublishedNodeEnd {
  type: "end";
  id: BusinessProcessNodeId;
}

/** Узел опубликованного графа. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessPublishedNode {
  start: BusinessProcessPublishedNodeStart,
  condition: BusinessProcessPublishedNodeCondition,
  membership_close: BusinessProcessPublishedNodeMembershipClose,
  membership_extend: BusinessProcessPublishedNodeMembershipExtend,
  task_create: BusinessProcessPublishedNodeTaskCreate,
  notification_send: BusinessProcessPublishedNodeNotificationSend,
  email_send: BusinessProcessPublishedNodeEmailSend,
  end: BusinessProcessPublishedNodeEnd,
}

/** Неизменяемое определение опубликованной версии. */

model BusinessProcessPublishedDefinition {
  schemaVersion: 1;
  eventType: BusinessProcessEventType;
  startNodeId: BusinessProcessNodeId;
  nodes: BusinessProcessPublishedNode[];
}

model BusinessProcessPosition {
  x: float64;
  y: float64;
}

model BusinessProcessViewport {
  x: float64;
  y: float64;
  zoom: float64;
}

/** UUID узла в записи координат. Допускаются обе формы, которые разбирает сервер. */
@pattern("^(?:[0-9A-Fa-f]{32}|[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12})$")
scalar BusinessProcessLayoutNodeId extends string;

/** Координаты по идентификатору узла и сохранённое положение камеры. */
model BusinessProcessLayout {
  @TypeSpec.Contract.recordKey(BusinessProcessLayoutNodeId)
  positions: Record<BusinessProcessPosition>;
  viewport?: BusinessProcessViewport | null;
}

model BusinessProcessDraft {
  id: BusinessProcessId;
  name: string;
  draftRevision: int64;
  definition: BusinessProcessDraftDefinition;
  layout: BusinessProcessLayout;
}

model BusinessProcessVersionSummary {
  id: BusinessProcessVersionId;
  versionNumber: int32;
  publishedAt: Instant;
}

model BusinessProcessPublishedVersion {
  ...BusinessProcessVersionSummary;
  definition: BusinessProcessPublishedDefinition;
  layout: BusinessProcessLayout;
}

/** Активная версия для события. Может принадлежать соседнему процессу того же события. */
model BusinessProcessActiveVersion {
  ...BusinessProcessVersionSummary;
  processId: BusinessProcessId;
  processName: string;
}

model BusinessProcessListItem {
  id: BusinessProcessId;
  name: string;
  eventType: BusinessProcessEventType;
  latestVersion: BusinessProcessVersionSummary | null;
  isActive: boolean;
  hasUnpublishedChanges: boolean;
}

model BusinessProcessListResponse {
  items: BusinessProcessListItem[];
  total: int64;
}

model BusinessProcessDetailResponse {
  draft: BusinessProcessDraft;
  latestVersion: BusinessProcessPublishedVersion | null;
  hasUnpublishedChanges: boolean;
  bindingRevision: int64;
  activeVersion: BusinessProcessActiveVersion | null;
}

model BusinessProcessCreateRequest {
  name: NonBlankName;
  eventType: BusinessProcessEventType;
}

model BusinessProcessSaveDraftRequest {
  id: BusinessProcessId;
  name: NonBlankName;
  expectedDraftRevision: int64;
  definition: BusinessProcessDraftDefinition;
  layout: BusinessProcessLayout;
}

model BusinessProcessPublishRequest {
  id: BusinessProcessId;
  expectedDraftRevision: int64;
  expectedBindingRevision: int64;
}

model BusinessProcessPublishResponse {
  versionId: BusinessProcessVersionId;
  versionNumber: int32;
  draftRevision: int64;
  bindingRevision: int64;
}

model BusinessProcessDisableRequest {
  id: BusinessProcessId;
  expectedBindingRevision: int64;
}

model BusinessProcessDisableResponse {
  bindingRevision: int64;
}

model BusinessProcessTemplate {
  key: string;
  revision: int32;
  name: string;
  description: string;
  eventType: BusinessProcessEventType;
}

model BusinessProcessCatalogResponse {
  templates: BusinessProcessTemplate[];
}

model BusinessProcessInstallTemplateRequest {
  templateKey: string;
}

model BusinessProcessComparisonFieldCapability {
  field: BusinessProcessComparisonField;
  valueType: BusinessProcessComparisonValueType;
  operators: BusinessProcessComparisonOperator[];
}

model BusinessProcessEventCapabilities {
  eventType: BusinessProcessEventType;
  nodeTypes: BusinessProcessNodeType[];
  comparisonFields: BusinessProcessComparisonFieldCapability[];
  textFields: BusinessProcessTextField[];
  taskAssignees: BusinessProcessTaskAssigneeType[];
  notificationRecipients: BusinessProcessNotificationRecipientType[];
  emailRecipients: BusinessProcessEmailRecipientType[];
}

model BusinessProcessEditorCapabilitiesResponse {
  events: BusinessProcessEventType[];
  selectedEvent: BusinessProcessEventCapabilities | null;
}

/** Проверка текущей схемы, включая несохранённые настройки. */
model BusinessProcessValidateRequest {
  definition: BusinessProcessDraftDefinition;
}

enum BusinessProcessIssueScope { process, node }
enum BusinessProcessOutput { next, onTrue, onFalse }

model BusinessProcessIssueField { kind: "field"; nodeId: BusinessProcessNodeId; path: string; }
model BusinessProcessIssueOutput { kind: "output"; nodeId: BusinessProcessNodeId; output: BusinessProcessOutput; }
model BusinessProcessIssueNode { kind: "node"; nodeId: BusinessProcessNodeId; }
model BusinessProcessIssueStart { kind: "start"; nodeId: BusinessProcessNodeId | null; }
model BusinessProcessIssuePalette { kind: "palette"; }

@discriminated(#{ discriminatorPropertyName: "kind", envelope: "none" })
union BusinessProcessIssueTarget {
  field: BusinessProcessIssueField,
  output: BusinessProcessIssueOutput,
  node: BusinessProcessIssueNode,
  start: BusinessProcessIssueStart,
  palette: BusinessProcessIssuePalette,
}

model BusinessProcessIssue {
  code: string;
  scope: BusinessProcessIssueScope;
  target: BusinessProcessIssueTarget;
}

model BusinessProcessValidationResponse {
  issues: BusinessProcessIssue[];
}

model BusinessProcessErrorResponse extends ErrorResponse {
  issues?: BusinessProcessIssue[];
}

@error
model BusinessProcessBadRequest {
  @statusCode statusCode: 400;
  @bodyRoot body: BusinessProcessErrorResponse;
}

/** Предпросмотр текущей схемы редактора на абонементе организации. */
model BusinessProcessPreviewRequest {
  definition: BusinessProcessDraftDefinition;
  membershipId: MembershipId;
}

model BusinessProcessPreviewOutcomeStart {
  type: "start";
}

model BusinessProcessPreviewComparison {
  path: string;
  actual: BusinessProcessComparisonValue | null;
  matched: boolean;
}

model BusinessProcessPreviewOutcomeCondition {
  type: "condition";
  matched: boolean;
  comparisons?: BusinessProcessPreviewComparison[] = #[];
}

model BusinessProcessPreviewOutcomeMembershipClose {
  type: "membership_close";
  closedOn: LocalDate;
}

model BusinessProcessPreviewOutcomeMembershipExtend {
  type: "membership_extend";
  endDate: LocalDate;
  reason: string;
}

model BusinessProcessPreviewOutcomeTaskCreate {
  type: "task_create";
  clientId: ClientId;
  title: string;
  description: string;
  dueDate: Instant | null;
  assigneeId: EmployeeId | null;
}

model BusinessProcessPreviewOutcomeNotificationSend {
  type: "notification_send";
  employeeId: EmployeeId;
  title: string;
  text: string;
}

model BusinessProcessPreviewOutcomeEmailSend {
  type: "email_send";
  to: string[];
  subject: string;
  text: string;
}

model BusinessProcessPreviewOutcomeEnd {
  type: "end";
}

/** Рассчитанный эффект узла. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union BusinessProcessPreviewOutcome {
  start: BusinessProcessPreviewOutcomeStart,
  condition: BusinessProcessPreviewOutcomeCondition,
  membership_close: BusinessProcessPreviewOutcomeMembershipClose,
  membership_extend: BusinessProcessPreviewOutcomeMembershipExtend,
  task_create: BusinessProcessPreviewOutcomeTaskCreate,
  notification_send: BusinessProcessPreviewOutcomeNotificationSend,
  email_send: BusinessProcessPreviewOutcomeEmailSend,
  end: BusinessProcessPreviewOutcomeEnd,
}

model BusinessProcessPreviewStep {
  nodeId: BusinessProcessNodeId;
  outcome: BusinessProcessPreviewOutcome;
}

model BusinessProcessPreviewResponse {
  steps: BusinessProcessPreviewStep[];
}

enum BusinessProcessRunState { READY, WAITING_EMAIL, FAILED, SUCCEEDED }

enum BusinessProcessStepState { PENDING, WAITING_EMAIL, FAILED, SUCCEEDED }

enum BusinessProcessEmailStatus { PENDING, SENT, FAILED }

/** Абонемент и клиент, связанные с исходным событием. */
model BusinessProcessRunSource {
  membershipId: MembershipId;
  membershipName: string;
  clientId: ClientId;
  clientName: string;
}

model BusinessProcessRunListItem {
  id: BusinessProcessRunId;
  processId: BusinessProcessId;
  processName: string;
  eventType: BusinessProcessEventType;
  version: BusinessProcessVersionSummary;
  source: BusinessProcessRunSource | null;
  state: BusinessProcessRunState;
  /** Статус письма текущего шага, пока запуск ожидает отправки или обработки её исхода. */
  waitingEmailStatus: BusinessProcessEmailStatus | null;
  createdAt: Instant;
  startedAt: Instant | null;
  finishedAt: Instant | null;
}

model BusinessProcessRunListResponse {
  items: BusinessProcessRunListItem[];
  total: int64;
}

model BusinessProcessAttemptError {
  code: string;
  message: string;
}

model BusinessProcessStepAttempt {
  attemptNumber: int32;
  startedAt: Instant;
  finishedAt: Instant | null;
  outcome: string | null;
  /** Разрешённые параметры конкретной попытки. */
  inputValues: Record<unknown> | null;
  error: BusinessProcessAttemptError | null;
}

/** Результат шлюза или ссылки и изменения, зафиксированные предметным шагом. */
model BusinessProcessStepResult {
  matched: boolean | null;
  nextNodeId: BusinessProcessNodeId | null;
  membershipId: MembershipId | null;
  endDate: LocalDate | null;
  taskId: TaskId | null;
  notificationId: NotificationId | null;
}

/** SENT означает подтверждённый приём сообщения сервером SMTP. */
model BusinessProcessStepEmail {
  id: OrgEmailId;
  status: BusinessProcessEmailStatus;
}

model BusinessProcessStep {
  id: BusinessProcessStepId;
  nodeId: BusinessProcessNodeId;
  state: BusinessProcessStepState;
  startedAt: Instant;
  finishedAt: Instant | null;
  lastFailureId: BusinessProcessFailureId | null;
  result: BusinessProcessStepResult | null;
  email: BusinessProcessStepEmail | null;
  attempts: BusinessProcessStepAttempt[];
}

/** Снимок версии запуска. При неподдерживаемой схеме оба поля графа равны null. */
model BusinessProcessRunVersion {
  ...BusinessProcessVersionSummary;
  definition: BusinessProcessPublishedDefinition | null;
  layout: BusinessProcessLayout | null;
}

model BusinessProcessRunDetailResponse {
  run: BusinessProcessRunListItem;
  version: BusinessProcessRunVersion;
  currentNodeId: BusinessProcessNodeId | null;
  nextAttemptAt: Instant | null;
  steps: BusinessProcessStep[];
}

model BusinessProcessRetryRequest {
  runId: BusinessProcessRunId;
  lastFailureId: BusinessProcessFailureId;
}

model NotificationSubjectSchemaBusinessProcessRun {
  type: "business_process_run";
  id: BusinessProcessRunId;
}

model NotificationSubjectSchemaNone {
  type: "none";
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union NotificationSubjectSchema {
  client: NotificationSubjectSchemaClient,
  group: NotificationSubjectSchemaGroup,
  business_process_run: NotificationSubjectSchemaBusinessProcessRun,
  none: NotificationSubjectSchemaNone,
}

model NotificationItem {
  id: Uuid;
  title: string;
  body: string;
  subject: NotificationSubjectSchema;
  isRead: boolean;
  createdAt: Instant;
}

model NotificationsResponse {
  notifications: NotificationItem[];
  unreadCount: int32;
}

enum OrgBalanceOperationType { replenishment, bonus, system_fee, admin_credit, admin_debit, login_verification }

model OrgBalanceJournalEntry {
  id: Uuid;
  amount: Money;
  balanceAfter: Money;
  operationType: OrgBalanceOperationType;
  description: string;
  createdAt: Instant;
}

model OrgBalanceDetailResponse {
  totalAmount: Money;
  history: OrgBalanceJournalEntry[];
}

model OrgSettingsResponse {
  name: string;
  timezone: string;
  currency: Currency;
}

model ParticipantDebitStateSchemaDebited {
  type: "debited";
  membership: DebitMembershipSchema;
}

model ParticipantDebitStateSchemaNoMembership {
  type: "no_membership";
}

model ParticipantDebitStateSchemaNotDebited {
  type: "not_debited";
}

model ParticipantDebitStateSchemaWillDebit {
  type: "will_debit";
  membership: DebitMembershipSchema;
  activates: boolean;
  freeze: DebitFreezeSchema | null;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union ParticipantDebitStateSchema {
  debited: ParticipantDebitStateSchemaDebited,
  no_membership: ParticipantDebitStateSchemaNoMembership,
  not_debited: ParticipantDebitStateSchemaNotDebited,
  will_debit: ParticipantDebitStateSchemaWillDebit,
}

model ParticipantDebitSchema {
  clientId: ClientId;
  debit: ParticipantDebitStateSchema;
}

model PaySaleRequest {
  saleId: SaleId;
  occurredOn: LocalDate;
  payment: PaymentInput;
  comment?: string | null = null;
}

model PaymentUrlResponse {
  paymentId: Uuid;
  confirmationUrl: string;
}

model PayoutAdvanceRequest {
  clientId: ClientId;
  cashAccountId: CashAccountId;
  amount: Money;
  occurredOn: LocalDate;
  comment?: string | null = null;
}

model PublicScheduleSessionSchema {
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  groupName: string;
  hall: string | null;
  disciplines: string[] | null;
  coaches: string[] | null;
  cancelled: boolean;
}

model PublicScheduleResponse {
  today: LocalDate;
  periodStart: LocalDate;
  periodEnd: LocalDate;
  sessions: PublicScheduleSessionSchema[];
}

model RenameClientDocRequest {
  clientId: ClientId;
  docId: ClientDocId;
  name: string;
}

model RemoveClientFromGroupRequest {
  clientIds: ClientId[];
  groupId: GroupId;
}

model RepayDebtRequest {
  membershipId: MembershipId;
  sessionIds: SessionId[];
}

enum ExportFormat {
  CSV: "csv",
  XLSX: "xlsx",
}

enum ReportBetter {
  UP: "up",
  DOWN: "down",
}

model ReportFilter {
  from?: LocalDate | null = null;
  to?: LocalDate | null = null;
  branchId?: BranchId | null = null;
}

model ReportValueAmount {
  type: "amount";
  amount: Money;
}

model ReportValueCount {
  type: "count";
  count: int64;
}

model ReportValuePercent {
  type: "percent";
  share: float64;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union ReportValue {
  amount: ReportValueAmount,
  count: ReportValueCount,
  percent: ReportValuePercent,
}

model ReportsTableExportRequest {
  filter?: ReportFilter = #{};
  format?: ExportFormat = ExportFormat.CSV;
}

model ReportsTableRow {
  reportId: string;
  label: string;
  value: ReportValue;
  base: ReportValue | null;
  better: ReportBetter;
}

model ReportsTableResponse {
  period: DateRange;
  basePeriod: DateRange;
  rows: ReportsTableRow[];
}

model RescheduleSessionRequest {
  newDate: LocalDate;
  newStartTime: LocalTime;
  newEndTime: LocalTime;
  newHallId: HallId;
}

enum ResendEmailStatus { QUEUED: "queued", ALREADY_CONFIRMED: "already_confirmed", RATE_LIMITED: "rate_limited" }

model ResendEmailConfirmationResponse {
  status: ResendEmailStatus;
  retryAfterSeconds: int32;
}

model ResetPasswordRequest {
  token: string;
  newPassword: string;
}

model RestoreClientRequest {
  clientIds: ClientId[];
}

model ReturnSaleRequest {
  saleId: SaleId;
  amount: Money;
  reason: string;
  cashAccountId?: CashAccountId | null = null;
}

model ReverseTransactionRequest {
  transactionId: LedgerTransactionId;
  reason: string;
}

model RevokeMembershipRequest {
  membershipId: MembershipId;
}

model RoleItem {
  id: Uuid;
  name: string;
  permissions: UserPermission[];
}

model RoleListResponse {
  roles: RoleItem[];
}

model SaleCashPartSchema {
  cashAccountId: CashAccountId;
  cashAccountName: string;
  amount: Money;
}

scalar SaleItemId extends Uuid;

enum SaleItemKind { MEMBERSHIP, SERVICE }

model SaleItemSchema {
  id: SaleItemId;
  kind: SaleItemKind;
  name: string;
  quantity: int32;
  unitPrice: Money;
  amount: Money;
}

model SaleOperationSchema {
  id: LedgerTransactionId;
  kind: LedgerKind;
  occurredOn: LocalDate;
  amount: Money;
  cash: SaleCashPartSchema[];
  fromAdvance: Money;
  performedBy: PerformedBy | null;
  comment: string | null;
  reversed: boolean;
  canReverse: boolean;
}

model SaleDetailResponse {
  id: SaleId;
  clientId: ClientId;
  soldOn: LocalDate;
  performedBy: PerformedBy | null;
  items: SaleItemSchema[];
  total: Money;
  paid: Money;
  returned: Money;
  debt: Money;
  paymentState: SalePaymentState;
  cancelledAt: Instant | null;
  cancelReason: string | null;
  operations: SaleOperationSchema[];
}

model SaleRequest {
  saleId: SaleId;
}

model SaveCashAccountRequest {
  id: CashAccountId;
  name: string;
  kind: CashAccountKind;
  branchId?: BranchId | null = null;
  openingBalance?: Money | null = null;
  openingOn?: LocalDate | null = null;
}

model SaveCashArticleRequest {
  id: CashArticleId;
  name: string;
  direction: CashDirection;
  parentId?: CashArticleId | null = null;
  isGroup?: boolean = false;
}

model SaveCustomFieldsRequest {
  entityType: string;
  fields: CustomFieldDefinition[];
}

model ScheduleDisciplineSchema {
  id: DisciplineId;
  name: string;
}

model ScheduleListRequest {
  from: LocalDate;
  to: LocalDate;
  disciplineIds?: DisciplineId[] = #[];
  hallIds?: HallId[] = #[];
  employeeIds?: EmployeeId[] = #[];
  groupIds?: GroupId[] = #[];
}

enum SessionColorKey { ORANGE, PURPLE, STEEL, CYAN, GREEN, LIME, LILAC, GREY, UNKNOWN }

model ScheduleSessionSchema {
  id: SessionId;
  group: ScheduleGroupSchema;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hall: ScheduleHallSchema;
  coaches: ScheduleCoachSchema[];
  disciplines: ScheduleDisciplineSchema[];
  status: SessionStatus;
  colorKey: SessionColorKey;
  coachesOverridden: boolean;
  rescheduledFrom: LocalDate | null;
  isManual: boolean;
}

model ScheduleListResponse {
  sessions: ScheduleSessionSchema[];
}

model ScheduleWidgetDetailResponse {
  id: ScheduleWidgetId;
  name: string;
  publicKey: string;
  enabled: boolean;
  horizon: WidgetHorizon;
  showCoaches: boolean;
  showHall: boolean;
  showDisciplines: boolean;
  excludedGroupIds: GroupId[];
}

model ScheduleWidgetIdRequest {
  id: ScheduleWidgetId;
}

model ScheduleWidgetListItem {
  id: ScheduleWidgetId;
  name: string;
  enabled: boolean;
}

model ScheduleWidgetListResponse {
  widgets: ScheduleWidgetListItem[];
}

model SendEmployeeAccessRequest {
  employeeId: EmployeeId;
  email: string;
  password: string;
}

model SendMessageRequest {
  clientId: ClientId;
  channelIntegrationId: ChannelIntegrationId;
  body: string;
  contactId?: ClientContactId | null = null;
}

model SessionDebitPreviewResponse {
  participants: ParticipantDebitSchema[];
}

model SessionDetailResponse {
  id: SessionId;
  groupId: GroupId;
  groupName: string;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hallId: HallId;
  status: SessionStatus;
  isManual: boolean;
  isRescheduled: boolean;
  notes: string | null;
  employeeIds?: EmployeeId[] = #[];
  isEmployeeAssignmentOverridden?: boolean = false;
}

model SessionItem {
  id: AuthSessionId;
  browser: string | null;
  os: string | null;
  platform: DevicePlatform;
  ip: string | null;
  createdAt: Instant;
  lastSeenAt: Instant;
  current: boolean;
}

model SessionJournalResponse {
  sessionId: SessionId;
  group: ScheduleGroupSchema;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hall: ScheduleHallSchema;
  coaches: ScheduleCoachSchema[];
  status: SessionStatus;
  hasStarted: boolean;
  participants: JournalParticipantSchema[];
}

model SessionListResponse {
  items: SessionItem[];
}

model SetChannelEnabledRequest {
  id: ChannelIntegrationId;
  enabled: boolean;
}

model SetClientAppEnabledRequest {
  enabled: boolean;
}

model SetGroupDisciplinesRequest {
  groupId: GroupId;
  disciplineIds: DisciplineId[];
}

model SetGroupEmployeesRequest {
  groupId: GroupId;
  employeeIds: EmployeeId[];
}

model SetGroupScheduleRequest {
  groupId: GroupId;
  effectiveFrom?: LocalDate | null = null;
  slots?: ScheduleSlot[] = #[];
}

model SetMedicalCertificateRequest {
  clientId: ClientId;
  validUntil: LocalDate;
  uploadId?: UploadId | null = null;
}

model SetSessionEmployeesRequest {
  sessionId: SessionId;
  employeeIds: EmployeeId[];
}

model SignUpRequest {
  companyName: NonBlankName;
  userName: NonBlankName;
  login: string;
  password: string;
  timezone: TimeZoneId;
  currency: Currency;
}

model SportCatalogNamesSchema {
  ru: string;
  en: string;
}

model SportCatalogDisciplineSchema {
  key: string;
  names: SportCatalogNamesSchema;
  aliases: string[];
}

model SportCatalogSportSchema {
  key: string;
  names: SportCatalogNamesSchema;
  disciplines: SportCatalogDisciplineSchema[];
}

model SportCatalogResponse {
  sports: SportCatalogSportSchema[];
}

model HelpArticleLinkSchema {
  id: string;
  title: string;
}

model HelpSectionSchema {
  title: string;
  articles: HelpArticleLinkSchema[];
}

model HelpListResponse {
  sections: HelpSectionSchema[];
}

model HelpArticleResponse {
  id: string;
  title: string;
  section: string;
  markdown: string;
}

model SwitchBranchRequest {
  branchId: BranchId;
}

model TariffPlanListRequest {
  includeArchived?: boolean = false;
}

model TariffPlanSchema {
  id: TariffPlanId;
  name: string;
  sessions: int32 | null;
  durationValue: int32;
  durationUnit: DurationUnit;
  price: Money;
  archived: boolean;
}

model TariffPlanListResponse {
  tariffs: TariffPlanSchema[];
}

model TaskDetailRequest {
  taskId: TaskId;
}

enum TaskStatus { PENDING, IN_PROGRESS, PAUSED, COMPLETED }

model TaskDetailResponse {
  id: TaskId;
  createdBy: EmployeeId | null;
  createdByName: string | null;
  assigneeId: EmployeeId | null;
  assigneeName: string | null;
  clientId: ClientId | null;
  clientName: string | null;
  title: string;
  description: string;
  status: TaskStatus;
  dueDate: Instant | null;
  dueDateEnd: Instant | null;
  completedAt: Instant | null;
  createdAt: Instant;
  attachments: UploadResponse[];
}

model TaskListItemSchema {
  id: TaskId;
  title: string;
  assigneeId: EmployeeId | null;
  assigneeName: string | null;
  clientId: ClientId | null;
  clientName: string | null;
  status: TaskStatus;
  dueDate: Instant | null;
  dueDateEnd: Instant | null;
}

model TaskListRequest {
  onlyMine?: boolean = false;
  statuses?: TaskStatus[] = #[];
  dueDateFrom?: Instant | null = null;
  dueDateTo?: Instant | null = null;
  clientId?: ClientId | null = null;
  searchText?: string | null = null;
  limit?: int32 = 50;
  offset?: int32 = 0;
}

model TaskListResponse {
  tasks: TaskListItemSchema[];
  total: int32;
}

model TerminateEmployeeSessionRequest {
  employeeId: EmployeeId;
  sessionId: AuthSessionId;
}

model TerminateSessionRequest {
  sessionId: AuthSessionId;
}

model TodaySessionItem {
  sessionId: SessionId;
  groupName: string;
  startTime: LocalTime;
  endTime: LocalTime;
  hallName: string;
}

model TodaySessionsResponse {
  date: LocalDate;
  sessions: TodaySessionItem[];
}

model TopUpAdvanceRequest {
  clientId: ClientId;
  occurredOn: LocalDate;
  payment: PaymentInput;
  comment?: string | null = null;
}

model TransferCashRequest {
  fromCashAccountId: CashAccountId;
  toCashAccountId: CashAccountId;
  amount: Money;
  occurredOn: LocalDate;
  comment?: string | null = null;
}

model TriageMessageSchema {
  id: InboundReceiptId;
  body: string;
  receivedAt: string;
}

model TriageChatMessagesResponse {
  messages: TriageMessageSchema[];
}

model UnassignTaskRequest {
  taskIds: TaskId[];
}

model UnblockEmployeeRequest {
  employeeId: EmployeeId;
}

model UnclosedSessionItem {
  sessionId: SessionId;
  groupName: string;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hallName: string;
}

model UnclosedSessionsResponse {
  sessions: UnclosedSessionItem[];
  total: int32;
}

model UnfreezeMembershipRequest {
  membershipId: MembershipId;
}

model UnpaidSessionSchema {
  sessionId: SessionId;
  date: LocalDate;
  startTime: LocalTime;
  groupId: GroupId;
  groupName: string;
}

model UnpaidSessionsRequest {
  membershipId: MembershipId;
}

model UnpaidSessionsResponse {
  sessions: UnpaidSessionSchema[];
}

model UpdateAttendanceControlSettingsRequest {
  overdueTaskEnabled: boolean;
  overdueTaskDelayMinutes: int32;
}

model UpdateAttendanceLabelRequest {
  id: AttendanceLabelId;
  name: string;
  position: int32;
}

model UpdateChannelIntegrationRequest {
  id: ChannelIntegrationId;
  name: NonBlankName;
  config: ChannelConfigChange;
}

model UpdateClientCardSectionsRequest {
  tasks: boolean;
  notes: boolean;
  chat: boolean;
  documents: boolean;
}

model UpdateDisciplineRequest {
  id: DisciplineId;
  name: NonBlankName;
}

model UpdateEmployeeRequest {
  id: EmployeeId;
  name: NonBlankName;
  phoneNo?: string | null = null;
  email?: string | null = null;
  avatarId?: UploadId | null = null;
  roleIds?: Uuid[] = #[];
  grantedPermissions?: UserPermission[] = #[];
  revokedPermissions?: UserPermission[] = #[];
  allBranchesAccess?: boolean = true;
  branchIds?: BranchId[] = #[];
}

model UpdateHallRequest {
  id: HallId;
  name: NonBlankName;
}

model UpdateLeadSourceRequest {
  id: LeadSourceId;
  name: NonBlankName;
  description?: string = "";
}

model UpdateMedicalCertificateSettingsRequest {
  enabled: boolean;
}

model UpdateMeRequest {
  name: NonBlankName;
  avatarId?: UploadId | null = null;
}

model UpdateOrgSettingsRequest {
  name: NonBlankName;
  timezone: TimeZoneId;
}

model UpdateRoleRequest {
  id: Uuid;
  name: NonBlankName;
  permissions: UserPermission[];
}

model UpdateTariffPlanRequest {
  id: TariffPlanId;
  name: NonBlankName;
  sessions: PositiveInt | null;
  durationValue: PositiveInt;
  durationUnit: DurationUnit;
  price: Money;
}

model UpdateTaskRequest {
  id: TaskId;
  title: NonBlankName;
  description: string;
  clientId: ClientId | null;
  dueDate: Instant | null;
  dueDateEnd: Instant | null;
}

model UpdateTaskStatusRequest {
  taskIds: TaskId[];
  status: TaskStatus;
}

model YookassaAmount {
  value: string;
  currency: string;
}

model YookassaWebhookPayment {
  id: string;
  status: string;
  amount: YookassaAmount;
}

model YookassaWebhook {
  type: string;
  event: string;
  object: YookassaWebhookPayment;
}

/** Операции CRM; по умолчанию требуют токен сотрудника. */
@useAuth(EmployeeJwt)
namespace Crm {
  /**
   * Access токен сотрудника: cookie веб-клиента или `Authorization: Bearer`.
   * Имя модели — ключ `auth-contexts` эмиттера axum в `tspconfig.yaml`.
   */
  model EmployeeJwt is BearerAuth;

  @noFuzz("AI-помощник выключен на стенде e2e")
  interface Assistant {
    @route("/assistant/dialogs/create") @post dialogsCreate(): AssistantDialogResponse | BadRequest | Unauthorized;
    @route("/assistant/dialogs/current") @get dialogsCurrent(): AssistantDialogResponse | BadRequest | Unauthorized;
    @route("/assistant/drafts/confirm") @post draftsConfirm(@bodyRoot body: AssistantConfirmRequest): AssistantConfirmResponse | BadRequest | Unauthorized;
    @route("/assistant/imports/confirm") @post importsConfirm(@bodyRoot body: AssistantImportConfirmRequest): AssistantImportConfirmResponse | BadRequest | Unauthorized;
    @route("/assistant/messages/send") @post messagesSend(@bodyRoot body: AssistantSendRequest): AssistantDialogResponse | BadRequest | Unauthorized;
    @route("/assistant/settings") @get settings(): AssistantSettingsResponse | BadRequest | Unauthorized;
    @route("/assistant/settings/update") @post settingsUpdate(@bodyRoot body: AssistantSettingsRequest): AssistantSettingsResponse | BadRequest | Unauthorized;
    @route("/assistant/status") @get status(): AssistantStatusResponse | BadRequest | Unauthorized;
  }

  interface Attendance {
    @route("/attendance/client") @get client(@query clientId: ClientId, @query from: LocalDate, @query to: LocalDate): ClientAttendanceResponse | BadRequest | Unauthorized;
    @route("/attendance/group") @get group(@query groupId: GroupId, @query from: LocalDate, @query to: LocalDate): GroupAttendanceResponse | BadRequest | Unauthorized;
    @route("/sessions/complete") @post complete(@bodyRoot body: CompleteSessionRequest): SessionJournalResponse | BadRequest | Unauthorized;
    @route("/sessions/debit-preview") @get debitPreview(@query sessionId: SessionId): SessionDebitPreviewResponse | BadRequest | Unauthorized;
    @route("/sessions/journal") @get journal(@query sessionId: SessionId): SessionJournalResponse | BadRequest | Unauthorized;
    @route("/sessions/journal/add-participant") @post journalAddParticipant(@bodyRoot body: JournalParticipantRequest): SessionJournalResponse | BadRequest | Unauthorized;
    @route("/sessions/journal/mark") @post journalMark(@bodyRoot body: MarkAttendanceRequest): SessionJournalResponse | BadRequest | Unauthorized;
    @route("/sessions/journal/mark-remaining-absent") @post journalMarkRemainingAbsent(@bodyRoot body: MarkRemainingAbsentRequest): SessionJournalResponse | BadRequest | Unauthorized;
    @route("/sessions/journal/remove-participant") @post journalRemoveParticipant(@bodyRoot body: JournalParticipantRequest): SessionJournalResponse | BadRequest | Unauthorized;
  }

  interface AttendanceLabels {
    @route("/attendance-labels/archive") @post archive(@bodyRoot body: AttendanceLabelRequest): void | BadRequest | Unauthorized;
    @route("/attendance-labels/create") @post create(@bodyRoot body: CreateAttendanceLabelRequest): void | BadRequest | Unauthorized;
    @route("/attendance-labels/list") @get list(@query includeArchived?: boolean = false): AttendanceLabelListResponse | BadRequest | Unauthorized;
    @route("/attendance-labels/restore") @post restore(@bodyRoot body: AttendanceLabelRequest): void | BadRequest | Unauthorized;
    @route("/attendance-labels/update") @post update(@bodyRoot body: UpdateAttendanceLabelRequest): void | BadRequest | Unauthorized;
  }

  interface Audit {
    @route("/audit/log") @get log(@query page?: int32 = 0, @query pageSize?: int32 = 50, @query actionType?: string | null, @query userId?: UserId | null, @query entityType?: string | null, @query from?: string | null, @query to?: string | null): AuditLogListResponse | BadRequest | Unauthorized;
    @route("/audit/log/users") @get logUsers(): AuditLogUsersResponse | BadRequest | Unauthorized;
  }

  interface Auth {
    /** Филиалы по логину и паролю; после 10 неверных паролей подряд за 15 минут — `LOGIN_TEMPORARILY_LOCKED`. */
    @route("/auth/branches") @useAuth(NoAuth) @post branches(@bodyRoot body: AuthBranchesRequest): AuthBranchesResponse | BadRequest | TooManyRequests;
    @route("/auth/confirm-email") @useAuth(NoAuth) @post confirmEmail(@bodyRoot body: ConfirmEmailRequest): ConfirmEmailResponse | BadRequest | TooManyRequests;
    @route("/auth/forgot-password") @useAuth(NoAuth) @post forgotPassword(@bodyRoot body: ForgotPasswordRequest): void | BadRequest | TooManyRequests;
    /** Вход; после 10 неверных паролей подряд за 15 минут — `LOGIN_TEMPORARILY_LOCKED` даже с верным паролем. */
    @route("/auth/login") @useAuth(NoAuth) @post login(@bodyRoot body: LoginRequest): LoginResponse | BadRequest | TooManyRequests;
    @route("/auth/logout") @noFuzz("завершает сессию прогона") @post logout(): void | BadRequest | Unauthorized;
    @route("/auth/my-branches") @get myBranches(): AuthBranchesResponse | BadRequest | Unauthorized;
    @route("/auth/refresh-token") @useAuth(NoAuth) @post refreshToken(): LoginResponse | BadRequest;
    @route("/auth/reset-password") @useAuth(NoAuth) @post resetPassword(@bodyRoot body: ResetPasswordRequest): void | BadRequest | TooManyRequests;
    @route("/auth/sessions") @get sessions(): SessionListResponse | BadRequest | Unauthorized;
    @route("/auth/sessions/terminate") @noFuzz("может завершить сессию прогона") @post sessionsTerminate(@bodyRoot body: TerminateSessionRequest): void | BadRequest | Unauthorized;
    @route("/auth/sessions/terminate-others") @noFuzz("завершает параллельные сессии прогона") @post sessionsTerminateOthers(): void | BadRequest | Unauthorized;
    @route("/auth/sign-up") @useAuth(NoAuth) @post signUp(@bodyRoot body: SignUpRequest): LoginResponse | BadRequest | TooManyRequests;
    @route("/auth/switch-branch") @noFuzz("меняет филиал сессии прогона") @post switchBranch(@bodyRoot body: SwitchBranchRequest): LoginResponse | BadRequest | Unauthorized;
  }

  interface Branches {
    @route("/branches/create") @post create(@bodyRoot body: BranchCreateRequest): void | BadRequest | Unauthorized;
    @route("/branches/delete") @noFuzz("может удалить текущий филиал сессии прогона") @post delete(@bodyRoot body: DeleteBranchRequest): void | BadRequest | Unauthorized;
    @route("/branches/list") @get list(): BranchListResponse | BadRequest | Unauthorized;
    @route("/branches/update") @post update(@bodyRoot body: BranchUpdateRequest): void | BadRequest | Unauthorized;
  }

  interface BusinessProcesses {
    @route("/business-processes/list") @get list(@query page?: int32 = 0, @query pageSize?: int32 = 50): BusinessProcessListResponse | BadRequest | Unauthorized;
    @route("/business-processes/detail") @get detail(@query id: BusinessProcessId): BusinessProcessDetailResponse | BadRequest | Unauthorized;
    @route("/business-processes/editor-capabilities") @get editorCapabilities(@query eventType?: BusinessProcessEventType): BusinessProcessEditorCapabilitiesResponse | BadRequest | Unauthorized;
    @route("/business-processes/create") @post create(@bodyRoot body: BusinessProcessCreateRequest): BusinessProcessDraft | BadRequest | Unauthorized;
    @route("/business-processes/save-draft") @post saveDraft(@bodyRoot body: BusinessProcessSaveDraftRequest): BusinessProcessDraft | BadRequest | Unauthorized;
    @route("/business-processes/publish") @post publish(@bodyRoot body: BusinessProcessPublishRequest): BusinessProcessPublishResponse | BusinessProcessBadRequest | Unauthorized;
    @route("/business-processes/disable") @post disable(@bodyRoot body: BusinessProcessDisableRequest): BusinessProcessDisableResponse | BadRequest | Unauthorized;
    @route("/business-processes/catalog") @get catalog(): BusinessProcessCatalogResponse | BadRequest | Unauthorized;
    @route("/business-processes/install-template") @post installTemplate(@bodyRoot body: BusinessProcessInstallTemplateRequest): BusinessProcessDraft | BadRequest | Unauthorized;
    @route("/business-processes/validate") @post validate(@bodyRoot body: BusinessProcessValidateRequest): BusinessProcessValidationResponse | BadRequest | Unauthorized;
    @route("/business-processes/preview") @post preview(@bodyRoot body: BusinessProcessPreviewRequest): BusinessProcessPreviewResponse | BusinessProcessBadRequest | Unauthorized;
    @route("/business-processes/runs/list") @get runsList(@query processId?: BusinessProcessId, @query page?: int32 = 0, @query pageSize?: int32 = 50): BusinessProcessRunListResponse | BadRequest | Unauthorized;
    @route("/business-processes/runs/detail") @get runsDetail(@query id: BusinessProcessRunId): BusinessProcessRunDetailResponse | BadRequest | Unauthorized;
    @route("/business-processes/runs/retry") @post runsRetry(@bodyRoot body: BusinessProcessRetryRequest): void | BadRequest | Unauthorized;
  }

  interface CashAccounts {
    @route("/finance/cash-accounts") @post list(): CashAccountBalancesResponse | BadRequest | Unauthorized;
    @route("/finance/cash-accounts/archive") @post archive(@bodyRoot body: ArchiveCashAccountRequest): void | BadRequest | Unauthorized;
    @route("/finance/cash-accounts/save") @post save(@bodyRoot body: SaveCashAccountRequest): void | BadRequest | Unauthorized;
  }

  interface CashArticles {
    @route("/finance/cash-articles") @post list(): CashArticlesResponse | BadRequest | Unauthorized;
    @route("/finance/cash-articles/archive") @post archive(@bodyRoot body: ArchiveCashArticleRequest): void | BadRequest | Unauthorized;
    @route("/finance/cash-articles/save") @post save(@bodyRoot body: SaveCashArticleRequest): void | BadRequest | Unauthorized;
  }

  interface Channels {
    @route("/channels/create") @noFuzz("внешняя интеграция: проверка токена бота в Telegram") @post create(@bodyRoot body: CreateChannelIntegrationRequest): void | BadRequest | Unauthorized;
    @route("/channels/delete") @post delete(@bodyRoot body: DeleteChannelIntegrationRequest): void | BadRequest | Unauthorized;
    @route("/channels/list") @get list(): ChannelListResponse | BadRequest | Unauthorized;
    @route("/channels/set-enabled") @post setEnabled(@bodyRoot body: SetChannelEnabledRequest): void | BadRequest | Unauthorized;
    @route("/channels/update") @noFuzz("внешняя интеграция: проверка токена бота в Telegram") @post update(@bodyRoot body: UpdateChannelIntegrationRequest): void | BadRequest | Unauthorized;
  }


  interface ClientAppAdmin {
    @route("/client-app-admin/bulk-invite") @noFuzz("отправляет приглашения клиентам по SMS или Telegram") @post bulkInvite(@bodyRoot body: ClientAppBulkInviteRequest): ClientAppBulkInviteResponse | BadRequest | Unauthorized;
    @route("/client-app-admin/client") @get client(@query clientId: ClientId): ClientAppClientAccessResponse | BadRequest | Unauthorized;
    @route("/client-app-admin/disable") @post disable(@bodyRoot body: ClientAppPhoneRequest): void | BadRequest | Unauthorized;
    @route("/client-app-admin/invite") @noFuzz("отправляет приглашение клиенту по SMS или Telegram") @post invite(@bodyRoot body: ClientAppClientRequest): ClientAppInviteResponse | BadRequest | Unauthorized;
    @route("/client-app-admin/invite-preview") @post invitePreview(@bodyRoot body: ClientAppBulkInviteRequest): ClientAppInvitePreviewResponse | BadRequest | Unauthorized;
    @route("/client-app-admin/remind") @noFuzz("отправляет напоминание клиенту по SMS или Telegram") @post remind(@bodyRoot body: ClientAppPhoneRequest): ClientAppInviteResponse | BadRequest | Unauthorized;
    @route("/client-app-admin/set-enabled") @post setEnabled(@bodyRoot body: SetClientAppEnabledRequest): ClientAppSettingsResponse | BadRequest | Unauthorized;
    @route("/client-app-admin/settings") @get settings(): ClientAppSettingsResponse | BadRequest | Unauthorized;
  }

  interface ClientImport {
    @route("/clients/import/commit") @post commit(@bodyRoot body: ClientImportCommitRequest): ClientImportCommitResponse | BadRequest | Unauthorized;
    @route("/clients/import/parse") @post parse(@bodyRoot body: ClientImportParseRequest): ClientImportParseResponse | BadRequest | Unauthorized;
  }

  interface ClientNotes {
    @route("/clients/notes/add") @post add(@bodyRoot body: AddClientNoteRequest): ClientNotesListResponse | BadRequest | Unauthorized;
    @route("/clients/notes/delete") @post delete(@bodyRoot body: DeleteClientNoteRequest): ClientNotesListResponse | BadRequest | Unauthorized;
    @route("/clients/notes/edit") @post edit(@bodyRoot body: EditClientNoteRequest): ClientNotesListResponse | BadRequest | Unauthorized;
    @route("/clients/notes/list") @get list(@query clientId: ClientId): ClientNotesListResponse | BadRequest | Unauthorized;
  }

  interface Clients {
    @route("/clients/add-to-group") @post addToGroup(@bodyRoot body: AddClientsToGroupRequest): void | BadRequest | Unauthorized;
    @route("/clients/add-to-groups") @post addToGroups(@bodyRoot body: AddClientToGroupsRequest): void | BadRequest | Unauthorized;
    @route("/clients/archive") @post archive(@bodyRoot body: ArchiveClientRequest): void | BadRequest | Unauthorized;
    @route("/clients/create") @post create(@bodyRoot body: CreateClientRequest): ClientDetailResponse | BadRequest | Unauthorized;
    @route("/clients/detail") @get detail(@query id: ClientId): ClientDetailResponse | BadRequest | Unauthorized;
    @route("/clients/docs/attach") @post docsAttach(@bodyRoot body: AttachClientDocRequest): void | BadRequest | Unauthorized;
    @route("/clients/docs/delete") @post docsDelete(@bodyRoot body: DeleteClientDocRequest): void | BadRequest | Unauthorized;
    @route("/clients/docs/rename") @post docsRename(@bodyRoot body: RenameClientDocRequest): void | BadRequest | Unauthorized;
    @route("/clients/edit") @post edit(@bodyRoot body: EditClientRequest): ClientDetailResponse | BadRequest | Unauthorized;
    @route("/clients/export") @post export(@bodyRoot body: ClientExportRequest): { @header contentType: "text/csv" | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"; @body body: bytes } | BadRequest | Unauthorized;
    @route("/clients/list") @post list(@bodyRoot body: ClientListRequest): ClientListResponse | BadRequest | Unauthorized;
    @route("/clients/medical-certificate/clear") @post medicalCertificateClear(@bodyRoot body: MedicalCertificateClientRequest): void | BadRequest | Unauthorized;
    @route("/clients/medical-certificate/confirm") @post medicalCertificateConfirm(@bodyRoot body: ConfirmMedicalCertificateRequest): void | BadRequest | Unauthorized;
    @route("/clients/medical-certificate/reject") @post medicalCertificateReject(@bodyRoot body: MedicalCertificateClientRequest): void | BadRequest | Unauthorized;
    @route("/clients/medical-certificate/set") @post medicalCertificateSet(@bodyRoot body: SetMedicalCertificateRequest): void | BadRequest | Unauthorized;
    @route("/clients/remove-from-group") @post removeFromGroup(@bodyRoot body: RemoveClientFromGroupRequest): void | BadRequest | Unauthorized;
    @route("/clients/restore") @post restore(@bodyRoot body: RestoreClientRequest): void | BadRequest | Unauthorized;
    @route("/clients/unpaid-sessions") @post unpaidSessions(@bodyRoot body: ClientUnpaidSessionsRequest): UnpaidSessionsResponse | BadRequest | Unauthorized;
  }

  interface CustomFields {
    @route("/custom-fields/list") @get list(@query entityType: string): CustomFieldDefinition[] | BadRequest | Unauthorized;
    @route("/custom-fields/save") @post save(@bodyRoot body: SaveCustomFieldsRequest): CustomFieldDefinition[] | BadRequest | Unauthorized;
  }

  interface Disciplines {
    @route("/disciplines/create") @post create(@bodyRoot body: CreateDisciplineRequest): void | BadRequest | Unauthorized;
    @route("/disciplines/delete") @post delete(@bodyRoot body: DeleteDisciplineRequest): void | BadRequest | Unauthorized;
    @route("/disciplines/list") @get list(): DisciplineListResponse | BadRequest | Unauthorized;
    @route("/disciplines/update") @post update(@bodyRoot body: UpdateDisciplineRequest): void | BadRequest | Unauthorized;
  }

  interface UserDisplaySettings {
    @route("/display-settings") @get get(): DisplaySettings | BadRequest | Unauthorized;
    @route("/display-settings/update") @post update(@bodyRoot body: DisplaySettings): DisplaySettings | BadRequest | Unauthorized;
  }

  interface Employees {
    @route("/employees/block") @noFuzz("может заблокировать владельца, от имени которого идёт прогон") @post block(@bodyRoot body: BlockEmployeeRequest): void | BadRequest | Unauthorized;
    @route("/employees/create") @post create(@bodyRoot body: CreateEmployeeRequest): EmployeeListItem | BadRequest | Unauthorized;
    @route("/employees/detail") @get detail(@query id: EmployeeId): EmployeeDetailResponse | BadRequest | Unauthorized;
    @route("/employees/list") @get list(): EmployeeListResponse | BadRequest | Unauthorized;
    @route("/employees/send-access") @post sendAccess(@bodyRoot body: SendEmployeeAccessRequest): void | BadRequest | Unauthorized;
    @route("/employees/sessions") @get sessions(@query employeeId: EmployeeId): SessionListResponse | BadRequest | Unauthorized;
    @route("/employees/sessions/terminate") @noFuzz("может завершить сессию прогона") @post sessionsTerminate(@bodyRoot body: TerminateEmployeeSessionRequest): void | BadRequest | Unauthorized;
    @route("/employees/unblock") @post unblock(@bodyRoot body: UnblockEmployeeRequest): void | BadRequest | Unauthorized;
    @route("/employees/update") @noFuzz("может отнять у владельца доступ к филиалу, под которым входит прогон") @post update(@bodyRoot body: UpdateEmployeeRequest): void | BadRequest | Unauthorized;
  }

  interface Finance {
    @route("/finance/advance/adjust") @post advanceAdjust(@bodyRoot body: AdjustAdvanceRequest): void | BadRequest | Unauthorized;
    @route("/finance/advance/payout") @post advancePayout(@bodyRoot body: PayoutAdvanceRequest): void | BadRequest | Unauthorized;
    @route("/finance/advance/top-up") @post advanceTopUp(@bodyRoot body: TopUpAdvanceRequest): void | BadRequest | Unauthorized;
    @route("/finance/cash-flow") @post cashFlow(@bodyRoot body: CashFlowReportRequest): CashFlowReportResponse | BadRequest | Unauthorized;
    @route("/finance/cash-flow/export") @post cashFlowExport(@bodyRoot body: CashFlowReportRequest): { @header contentType: "text/csv" | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"; @body body: bytes } | BadRequest | Unauthorized;
    @route("/finance/client-ledger") @post clientLedger(@bodyRoot body: ClientLedgerRequest): ClientLedgerResponse | BadRequest | Unauthorized;
    @route("/finance/client-payment-options") @post clientPaymentOptions(@bodyRoot body: ClientLedgerRequest): ClientLedgerResponse | BadRequest | Unauthorized;
    @route("/finance/expense") @post expense(@bodyRoot body: CashOperationRequest): void | BadRequest | Unauthorized;
    @route("/finance/income") @post income(@bodyRoot body: CashOperationRequest): void | BadRequest | Unauthorized;
    @route("/finance/journal") @post journal(@bodyRoot body: CashJournalRequest): CashJournalResponse | BadRequest | Unauthorized;
    @route("/finance/journal/export") @post journalExport(@bodyRoot body: CashJournalRequest): { @header contentType: "text/csv" | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"; @body body: bytes } | BadRequest | Unauthorized;
    @route("/finance/operations/reverse") @post operationsReverse(@bodyRoot body: ReverseTransactionRequest): void | BadRequest | Unauthorized;
    @route("/finance/payments/reverse") @post paymentsReverse(@bodyRoot body: ReverseTransactionRequest): void | BadRequest | Unauthorized;
    @route("/finance/transfer") @post transfer(@bodyRoot body: TransferCashRequest): void | BadRequest | Unauthorized;
  }

  interface Groups {
    @route("/groups/create") @post create(@bodyRoot body: GroupCreateRequest): GroupDetailResponse | BadRequest | Unauthorized;
    @route("/groups/detail") @get detail(@query id: GroupId): GroupDetailResponse | BadRequest | Unauthorized;
    @route("/groups/edit") @post edit(@bodyRoot body: EditGroupRequest): GroupDetailResponse | BadRequest | Unauthorized;
    @route("/groups/list") @post list(@bodyRoot body: GroupListRequest): GroupListResponse | BadRequest | Unauthorized;
    @route("/groups/list-for-select") @get listForSelect(): GroupSelectItem[] | BadRequest | Unauthorized;
    @route("/groups/roster") @get roster(@query groupId: GroupId): GroupRosterResponse | BadRequest | Unauthorized;
    @route("/groups/sessions") @get sessions(@query groupId: GroupId, @query from: LocalDate, @query to: LocalDate): GroupSessionsResponse | BadRequest | Unauthorized;
    @route("/groups/set-disciplines") @post setDisciplines(@bodyRoot body: SetGroupDisciplinesRequest): void | BadRequest | Unauthorized;
    @route("/groups/set-employees") @post setEmployees(@bodyRoot body: SetGroupEmployeesRequest): void | BadRequest | Unauthorized;
    @route("/groups/set-schedule") @post setSchedule(@bodyRoot body: SetGroupScheduleRequest): GroupDetailResponse | BadRequest | Unauthorized;
  }

  interface Halls {
    @route("/halls/create") @post create(@bodyRoot body: CreateHallRequest): void | BadRequest | Unauthorized;
    @route("/halls/delete") @post delete(@bodyRoot body: DeleteHallRequest): void | BadRequest | Unauthorized;
    @route("/halls/list") @get list(): HallListResponse | BadRequest | Unauthorized;
    @route("/halls/update") @post update(@bodyRoot body: UpdateHallRequest): void | BadRequest | Unauthorized;
  }

  interface Help {
    @route("/help/list") @get list(): HelpListResponse | BadRequest | Unauthorized;
    @route("/help/article") @get article(@query id: string): HelpArticleResponse | BadRequest | Unauthorized;
  }

  interface Home {
    @route("/home/today-sessions") @get todaySessions(): TodaySessionsResponse | BadRequest | Unauthorized;
    @route("/home/unclosed-sessions") @get unclosedSessions(@query limit?: int32 = 10): UnclosedSessionsResponse | BadRequest | Unauthorized;
  }

  interface LeadSources {
    @route("/lead-sources/create") @post create(@bodyRoot body: CreateLeadSourceRequest): void | BadRequest | Unauthorized;
    @route("/lead-sources/delete") @post delete(@bodyRoot body: DeleteLeadSourceRequest): void | BadRequest | Unauthorized;
    @route("/lead-sources/list") @get list(): LeadSourceListResponse | BadRequest | Unauthorized;
    @route("/lead-sources/update") @post update(@bodyRoot body: UpdateLeadSourceRequest): void | BadRequest | Unauthorized;
  }

  interface Memberships {
    @route("/memberships/close") @post close(@bodyRoot body: CloseMembershipRequest): void | BadRequest | Unauthorized;
    @route("/memberships/extend") @post extend(@bodyRoot body: ExtendMembershipRequest): void | BadRequest | Unauthorized;
    @route("/memberships/freeze") @post freeze(@bodyRoot body: FreezeMembershipRequest): void | BadRequest | Unauthorized;
    @route("/memberships/history") @post history(@bodyRoot body: MembershipHistoryRequest): MembershipHistoryResponse | BadRequest | Unauthorized;
    @route("/memberships/issue") @post issue(@bodyRoot body: IssueMembershipRequest): void | BadRequest | Unauthorized;
    @route("/memberships/list") @post list(@bodyRoot body: MembershipListRequest): MembershipListResponse | BadRequest | Unauthorized;
    @route("/memberships/repay-debt") @post repayDebt(@bodyRoot body: RepayDebtRequest): void | BadRequest | Unauthorized;
    @route("/memberships/revoke") @post revoke(@bodyRoot body: RevokeMembershipRequest): void | BadRequest | Unauthorized;
    @route("/memberships/unfreeze") @post unfreeze(@bodyRoot body: UnfreezeMembershipRequest): void | BadRequest | Unauthorized;
    @route("/memberships/unpaid-sessions") @post unpaidSessions(@bodyRoot body: UnpaidSessionsRequest): UnpaidSessionsResponse | BadRequest | Unauthorized;
  }

  interface Messaging {
    @route("/messaging/channels") @get channels(@query clientId: ClientId): ClientChannelsResponse | BadRequest | Unauthorized;
    @route("/messaging/conversation") @get conversation(@query clientId: ClientId): ConversationResponse | BadRequest | Unauthorized;
    @route("/messaging/conversation/read") @post conversationRead(@bodyRoot body: MarkConversationReadRequest): void | BadRequest | Unauthorized;
    @route("/messaging/inbox/counter") @get inboxCounter(): InboxCounterResponse | BadRequest | Unauthorized;
    @route("/messaging/inbox/list") @get inboxList(@query filter?: InboxFilterSchema = InboxFilterSchema.ALL, @query limit?: int32 = 50, @query offset?: int32 = 0): InboxListResponse | BadRequest | Unauthorized;
    @route("/messaging/send") @post send(@bodyRoot body: SendMessageRequest): ConversationResponse | BadRequest | Unauthorized;
    @route("/messaging/triage/assign") @post triageAssign(@bodyRoot body: AssignChatRequest): void | BadRequest | Unauthorized;
    @route("/messaging/triage/chat") @get triageChat(@query integrationId: ChannelIntegrationId, @query address: string): TriageChatMessagesResponse | BadRequest | Unauthorized;
  }

  interface Notifications {
    /** Возвращает уведомления получателя. Фильтр id ограничивает список, unreadCount остаётся общим. */
    @route("/notifications") @get list(@query isRead?: boolean | null, @query id?: NotificationId): NotificationsResponse | BadRequest | Unauthorized;
    @route("/notifications/mark-all-read") @post markAllRead(): void | BadRequest | Unauthorized;
    @route("/notifications/mark-as-read") @post markAsRead(@bodyRoot body: MarkNotificationsReadRequest): void | BadRequest | Unauthorized;
  }

  interface Org {
    @route("/org/attendance-control") @get attendanceControl(): AttendanceControlSettingsResponse | BadRequest | Unauthorized;
    @route("/org/attendance-control/update") @post attendanceControlUpdate(@bodyRoot body: UpdateAttendanceControlSettingsRequest): AttendanceControlSettingsResponse | BadRequest | Unauthorized;
    @route("/org/client-card") @get clientCard(): ClientCardSectionsResponse | BadRequest | Unauthorized;
    @route("/org/client-card/update") @post clientCardUpdate(@bodyRoot body: UpdateClientCardSectionsRequest): ClientCardSectionsResponse | BadRequest | Unauthorized;
    @route("/org/medical-certificates") @get medicalCertificates(): MedicalCertificateSettingsResponse | BadRequest | Unauthorized;
    @route("/org/medical-certificates/update") @post medicalCertificatesUpdate(@bodyRoot body: UpdateMedicalCertificateSettingsRequest): MedicalCertificateSettingsResponse | BadRequest | Unauthorized;
    @route("/org/settings") @get settings(): OrgSettingsResponse | BadRequest | Unauthorized;
    @route("/org/settings/update") @post settingsUpdate(@bodyRoot body: UpdateOrgSettingsRequest): OrgSettingsResponse | BadRequest | Unauthorized;
  }

  interface OrgBalance {
    @route("/org-balance/detail") @get detail(): OrgBalanceDetailResponse | BadRequest | Unauthorized;
  }

  interface Payments {
    @route("/payments/initiate") @noFuzz("внешняя интеграция: ЮKassa") @post initiate(@bodyRoot body: InitiatePaymentRequest): PaymentUrlResponse | BadRequest | Unauthorized;
  }

  interface Profile {
    @route("/auth/me") @get get(): AuthMeResponse | BadRequest | Unauthorized;
    @route("/auth/me/change-password") @noFuzz("меняет пароль, по которому прогон обновляет токен") @post changePassword(@bodyRoot body: ChangePasswordRequest): void | BadRequest | Unauthorized;
    @route("/auth/me/resend-email-confirmation") @post resendEmailConfirmation(): ResendEmailConfirmationResponse | BadRequest | Unauthorized;
    @route("/auth/me/update") @post update(@bodyRoot body: UpdateMeRequest): void | BadRequest | Unauthorized;
  }

  interface PublicSchedule {
    @route("/public/schedule-widget") @useAuth(NoAuth) @get scheduleWidget(@query key: string, @query from?: LocalDate | null, @query to?: LocalDate | null): PublicScheduleResponse | BadRequest;
  }

  interface Reports {
    @route("/reports/table") @post table(@bodyRoot body: ReportFilter): ReportsTableResponse | BadRequest | Unauthorized;
    @route("/reports/table/export") @post tableExport(@bodyRoot body: ReportsTableExportRequest): { @header contentType: "text/csv" | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"; @body body: bytes } | BadRequest | Unauthorized;
  }

  interface Roles {
    @route("/employees/roles") @get list(): RoleListResponse | BadRequest | Unauthorized;
    @route("/employees/roles/create") @post create(@bodyRoot body: CreateRoleRequest): RoleItem | BadRequest | Unauthorized;
    @route("/employees/roles/update") @post update(@bodyRoot body: UpdateRoleRequest): RoleItem | BadRequest | Unauthorized;
  }

  interface Sales {
    @route("/sales/cancel") @post cancel(@bodyRoot body: CancelSaleRequest): void | BadRequest | Unauthorized;
    @route("/sales/create") @post create(@bodyRoot body: CreateSaleRequest): void | BadRequest | Unauthorized;
    @route("/sales/detail") @post detail(@bodyRoot body: SaleRequest): SaleDetailResponse | BadRequest | Unauthorized;
    @route("/sales/pay") @post pay(@bodyRoot body: PaySaleRequest): void | BadRequest | Unauthorized;
    @route("/sales/return") @post `return`(@bodyRoot body: ReturnSaleRequest): void | BadRequest | Unauthorized;
  }

  interface Schedule {
    @route("/schedule/list") @post list(@bodyRoot body: ScheduleListRequest): ScheduleListResponse | BadRequest | Unauthorized;
  }

  interface ScheduleWidgets {
    @route("/schedule-widgets/create") @post create(@bodyRoot body: CreateScheduleWidgetRequest): ScheduleWidgetDetailResponse | BadRequest | Unauthorized;
    @route("/schedule-widgets/delete") @post delete(@bodyRoot body: ScheduleWidgetIdRequest): void | BadRequest | Unauthorized;
    @route("/schedule-widgets/detail") @get detail(@query id: ScheduleWidgetId): ScheduleWidgetDetailResponse | BadRequest | Unauthorized;
    @route("/schedule-widgets/edit") @post edit(@bodyRoot body: EditScheduleWidgetRequest): ScheduleWidgetDetailResponse | BadRequest | Unauthorized;
    @route("/schedule-widgets/list") @get list(): ScheduleWidgetListResponse | BadRequest | Unauthorized;
    @route("/schedule-widgets/regenerate-key") @post regenerateKey(@bodyRoot body: ScheduleWidgetIdRequest): ScheduleWidgetDetailResponse | BadRequest | Unauthorized;
  }

  interface Sessions {
    @route("/sessions/create") @post create(@bodyRoot body: CreateSessionRequest): SessionDetailResponse | BadRequest | Unauthorized;
    @route("/sessions/detail") @get detail(@query id: SessionId): SessionDetailResponse | BadRequest | Unauthorized;
    @route("/sessions/set-employees") @post setEmployees(@bodyRoot body: SetSessionEmployeesRequest): SessionDetailResponse | BadRequest | Unauthorized;
    @route("/sessions/{id}/cancel") @post cancel(@path id: SessionId): void | BadRequest | Unauthorized;
    @route("/sessions/{id}/reschedule") @post reschedule(@path id: SessionId, @bodyRoot body: RescheduleSessionRequest): SessionDetailResponse | BadRequest | Unauthorized;
  }

  interface SportCatalog {
    @route("/sport-catalog/list") @get list(): SportCatalogResponse | BadRequest | Unauthorized;
  }

  interface Tariffs {
    @route("/tariffs/archive") @post archive(@bodyRoot body: ArchiveTariffPlanRequest): void | BadRequest | Unauthorized;
    @route("/tariffs/create") @post create(@bodyRoot body: CreateTariffPlanRequest): void | BadRequest | Unauthorized;
    @route("/tariffs/list") @post list(@bodyRoot body: TariffPlanListRequest): TariffPlanListResponse | BadRequest | Unauthorized;
    @route("/tariffs/update") @post update(@bodyRoot body: UpdateTariffPlanRequest): void | BadRequest | Unauthorized;
  }

  interface Tasks {
    @route("/tasks/assign") @post assign(@bodyRoot body: AssignTaskRequest): BulkUpdateTasksResponse | BadRequest | Unauthorized;
    @route("/tasks/attach") @post attach(@bodyRoot body: AttachTaskUploadRequest): TaskDetailResponse | BadRequest | Unauthorized;
    @route("/tasks/create") @post create(@bodyRoot body: CreateTaskRequest): TaskDetailResponse | BadRequest | Unauthorized;
    @route("/tasks/detach") @post detach(@bodyRoot body: DetachTaskUploadRequest): TaskDetailResponse | BadRequest | Unauthorized;
    @route("/tasks/detail") @post detail(@bodyRoot body: TaskDetailRequest): TaskDetailResponse | BadRequest | Unauthorized;
    @route("/tasks/list") @post list(@bodyRoot body: TaskListRequest): TaskListResponse | BadRequest | Unauthorized;
    @route("/tasks/status") @post status(@bodyRoot body: UpdateTaskStatusRequest): BulkUpdateTasksResponse | BadRequest | Unauthorized;
    @route("/tasks/unassign") @post unassign(@bodyRoot body: UnassignTaskRequest): BulkUpdateTasksResponse | BadRequest | Unauthorized;
    @route("/tasks/update") @post update(@bodyRoot body: UpdateTaskRequest): TaskDetailResponse | BadRequest | Unauthorized;
  }

  interface Uploads {
    @route("/upload") @post upload(@header contentType: "multipart/form-data", @multipartBody body: { file: HttpPart<File> }): UploadResponse | BadRequest | Unauthorized;
    @route("/upload/info") @get info(@query id: UploadId): UploadResponse | BadRequest | Unauthorized;
  }
}

/** Операции кабинета клиента; по умолчанию требуют токен клиента. */
@useAuth(ClientJwt)
namespace Cabinet {
  /**
   * Access токен кабинета клиента: cookie веб-кабинета или `Authorization: Bearer` мобильного приложения.
   * Имя модели — ключ `auth-contexts` эмиттера axum в `tspconfig.yaml`.
   */
  model ClientJwt is BearerAuth;

  interface ClientApp {
    @route("/client-app/absence-notices/cancel") @post absenceNoticesCancel(@bodyRoot body: ClientAppAbsenceNoticeRequest): void | BadRequest | Unauthorized;
    @route("/client-app/absence-notices/create") @post absenceNoticesCreate(@bodyRoot body: ClientAppAbsenceNoticeRequest): void | BadRequest | Unauthorized;
    @route("/client-app/balance") @get balance(@query orgId: OrgId, @query clientId: ClientId): ClientAppBalanceResponse | BadRequest | Unauthorized;
    @route("/client-app/connect") @post connect(@bodyRoot body: ClientAppInvitationRequest): void | BadRequest | Unauthorized;
    @route("/client-app/home") @get home(@query orgId: OrgId, @query clientId: ClientId): ClientAppHomeResponse | BadRequest | Unauthorized;
    @route("/client-app/invitations") @get invitations(): ClientAppInvitationsResponse | BadRequest | Unauthorized;
    @route("/client-app/medical-certificate") @get medicalCertificate(@query orgId: OrgId, @query clientId: ClientId): ClientAppMedicalCertificateResponse | BadRequest | Unauthorized;
    @route("/client-app/medical-certificate/upload") @post medicalCertificateUpload(@header contentType: "multipart/form-data", @multipartBody body: { orgId: HttpPart<OrgId>; clientId: HttpPart<ClientId>; file: HttpPart<File> }): void | BadRequest | Unauthorized;
    @route("/client-app/memberships") @get memberships(@query orgId: OrgId, @query clientId: ClientId): ClientAppMembershipsResponse | BadRequest | Unauthorized;
    @route("/client-app/not-me") @post notMe(@bodyRoot body: ClientAppInvitationRequest): void | BadRequest | Unauthorized;
    @route("/client-app/privacy-policy") @useAuth(NoAuth) @get privacyPolicy(): ClientAppDocumentResponse | BadRequest;
    @route("/client-app/profiles") @get profiles(): ClientAppProfilesResponse | BadRequest | Unauthorized;
    @route("/client-app/schedule") @get schedule(@query orgId: OrgId, @query clientId: ClientId, @query weekOf?: LocalDate | null): ClientAppScheduleResponse | BadRequest | Unauthorized;
    @route("/client-app/visits") @get visits(@query orgId: OrgId, @query clientId: ClientId, @query monthOf?: LocalDate | null): ClientAppVisitsResponse | BadRequest | Unauthorized;
  }

  interface ClientAppAuth {
    @route("/client-app/account/delete") @noFuzz("удаляет аккаунт клиента, от имени которого идёт прогон") @post accountDelete(): void | BadRequest | Unauthorized;
    @route("/client-app/auth/login") @useAuth(NoAuth) @post login(@bodyRoot body: ClientAppLoginRequest): void | BadRequest | TooManyRequests;
    @route("/client-app/auth/logout") @noFuzz("завершает сессию прогона") @post logout(): void | BadRequest | Unauthorized;
    @route("/client-app/auth/mobile/login") @useAuth(NoAuth) @post mobileLogin(@bodyRoot body: ClientAppLoginRequest): ClientAppTokensResponse | BadRequest | TooManyRequests;
    @route("/client-app/auth/mobile/refresh") @useAuth(NoAuth) @post mobileRefresh(@bodyRoot body: ClientAppRefreshRequest): ClientAppTokensResponse | BadRequest | Unauthorized;
    @route("/client-app/auth/refresh") @useAuth(NoAuth) @post refresh(): void | BadRequest | Unauthorized;
    @route("/client-app/auth/request-call") @useAuth(NoAuth) @post requestCall(@bodyRoot body: ClientAppRequestCallRequest): ClientAppRequestCallResponse | BadRequest | TooManyRequests;
    @route("/client-app/auth/request-code") @noFuzz("внешняя интеграция: отправка кода по SMS") @useAuth(NoAuth) @post requestCode(@bodyRoot body: ClientAppRequestCodeRequest): ClientAppRequestCodeResponse | BadRequest | TooManyRequests;
    @route("/client-app/sessions") @get sessions(): ClientAppSessionsResponse | BadRequest | Unauthorized;
    @route("/client-app/sessions/terminate") @noFuzz("может завершить сессию прогона") @post sessionsTerminate(@bodyRoot body: ClientAppTerminateSessionRequest): void | BadRequest | Unauthorized;
    @route("/client-app/sessions/terminate-others") @noFuzz("завершает параллельные сессии прогона") @post sessionsTerminateOthers(): void | BadRequest | Unauthorized;
  }
}

/** API операторов. Basic Auth проверяет nginx, маршруты доступны только через закрытый сокет. */
@route("/platform-admin")
namespace PlatformAdmin {
  enum AdminDirection { CREDIT, DEBIT }
  enum AdminDemoProfile { SMALL, MEDIUM, LARGE }
  enum AdminRetryScope { EVENT, ORGANIZATION, PLATFORM }
  enum AdminAction { CREDIT, DEBIT, SEED, RESET_PASSWORD, RETRY_FAILED }
  enum AdminTargetKind { ORGANIZATION, USER, EVENT, PLATFORM, UNKNOWN }

  model AdminStats {
    total: int64;
    recent: int64;
    negative: int64;
  }

  model AdminOrganization {
    id: OrgId;
    name: string;
    ownerLogin: string | null;
    currency: Currency;
    /** Целое число в минимальных единицах, строкой для точной передачи сумм. */
    balance: string;
  }

  model AdminUser {
    id: UserId;
    login: string;
  }

  model AdminAdjustmentInput {
    @minValue(1) @maxValue(9007199254740991) amount: int64;
    description: string;
  }

  model AdminAdjustmentConfirmation {
    ...AdminAdjustmentInput;
    key: Uuid;
    currency: Currency;
    before: string;
  }

  model AdminAdjustment {
    currency: Currency;
    amount: string;
    description: string;
    before: string;
    after: string;
  }

  model AdminSeedInput {
    profile?: AdminDemoProfile;
    seed?: int32;
  }

  model AdminSeedResult {
    clients: int64;
    groups: int64;
    sessions: int64;
    sales: int64;
  }

  model AdminPasswordInput {
    password: string;
    confirmation: string;
  }

  model AdminRetryInput {
    scope: AdminRetryScope;
    orgId?: OrgId;
    eventId?: Uuid;
  }

  model AdminRetryResult {
    scope: AdminRetryScope;
    orgId: OrgId | null;
    eventId: Uuid | null;
    count: int64;
  }

  model AdminRetryPreview {
    ...AdminRetryResult;
    confirmation: string;
  }

  model AdminRetryConfirmation {
    ...AdminRetryInput;
    confirmation: string;
  }

  model AdminAuditEntry {
    id: Uuid;
    time: Instant;
    operator: string;
    action: AdminAction;
    target: AdminTargetKind;
    orgId: OrgId | null;
    userId: UserId | null;
    login: string | null;
    eventId: Uuid | null;
    succeeded: boolean;
    reason: string | null;
    adjustment: AdminAdjustment | null;
    demo: AdminSeedResult | null;
    retry: AdminRetryResult | null;
  }

  @noFuzz("административный listener отделён от публичного стенда")
  interface AdminPlatform {
    @route("/stats") @get stats(): AdminStats;
    @route("/organizations") @get organizations(@query q?: string, @query negative?: boolean): AdminOrganization[];
    @route("/organization") @get organization(@query orgId: OrgId): AdminOrganization;
    @route("/audit") @get audit(@query operator?: string, @query orgId?: OrgId, @query user?: string, @query action?: AdminAction, @query before?: Uuid): AdminAuditEntry[];
    @route("/balance/preview") @post previewAdjustment(@query orgId: OrgId, @query direction: AdminDirection, @bodyRoot body: AdminAdjustmentInput): AdminAdjustment | BadRequest;
    @route("/balance/credit") @post credit(@query orgId: OrgId, @bodyRoot body: AdminAdjustmentConfirmation): AdminAdjustment | BadRequest;
    @route("/balance/debit") @post debit(@query orgId: OrgId, @bodyRoot body: AdminAdjustmentConfirmation): AdminAdjustment | BadRequest;
    @route("/organization/seed") @post seed(@query orgId: OrgId, @bodyRoot body: AdminSeedInput): AdminSeedResult | BadRequest;
    @route("/user") @get user(@query login: string): AdminUser | BadRequest;
    @route("/user/reset-password") @post resetPassword(@query userId: UserId, @query login: string, @bodyRoot body: AdminPasswordInput): void | BadRequest;
    @route("/events/preview") @post previewRetry(@bodyRoot body: AdminRetryInput): AdminRetryPreview | BadRequest;
    @route("/events/retry") @post retry(@bodyRoot body: AdminRetryConfirmation): AdminRetryResult | BadRequest;
  }
}
