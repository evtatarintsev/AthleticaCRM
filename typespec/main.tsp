// Спека HTTP API Athletica — источник истины для кода сервера и клиентов, см. typespec/README.md.

import "@typespec/http";

using Http;

@service(#{ title: "Athletica CRM API" })
@route("/api")
namespace Athletica;

/** Бизнес-ошибка: HTTP 400 с кодом и сообщением. */
@error
model BadRequest {
  @statusCode statusCode: 400;
  @bodyRoot body: ErrorResponse;
}

@maxLength(2000) scalar ClientNoteText extends string;

@format("uuid") scalar Uuid extends string;

@minLength(1) scalar NonBlankName extends string;

@minValue(7) @maxValue(90) scalar WidgetHorizon extends int32;

@minValue(1) scalar PositiveInt extends int32;

enum ActivationMode { IMMEDIATE, ON_DATE, ON_FIRST_VISIT }

enum ActivationReason { ON_ISSUE, ON_DATE, ON_DEADLINE, FIRST_VISIT }

@format("uuid") scalar ClientId extends string;

model AddClientNoteRequest {
  clientId: ClientId;
  text: ClientNoteText;
}

@format("uuid") scalar GroupId extends string;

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

@format("uuid") scalar CashAccountId extends string;

model ArchiveCashAccountRequest {
  id: CashAccountId;
  archived: boolean;
}

@format("uuid") scalar CashArticleId extends string;

model ArchiveCashArticleRequest {
  id: CashArticleId;
  archived: boolean;
}

model ArchiveClientRequest {
  clientIds: ClientId[];
}

@format("uuid") scalar TariffPlanId extends string;

model ArchiveTariffPlanRequest {
  id: TariffPlanId;
  archived: boolean;
}

@format("uuid") scalar ChannelIntegrationId extends string;

model AssignChatRequest {
  integrationId: ChannelIntegrationId;
  address: string;
  clientId: ClientId;
}

@format("uuid") scalar EmployeeId extends string;

@format("uuid") scalar TaskId extends string;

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
  label: string | null;
  isPrimary: boolean;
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
  birthday: LocalDate | null;
  contacts: ClientContactInput[];
  customFields: CustomFieldValue[];
  customFieldLabels: Record<string>;
}

enum AssistantDraftStatus { pending, executed, superseded }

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

enum AssistantImportRowError { name_required, gender_required, invalid_date, invalid_contact, invalid_field, field_required }

enum AssistantImportRowStatus { ready, exists, duplicate_in_file, possible_duplicate, error }

enum AssistantImportWarning { uncertain, contact_dropped, possible_duplicate }

model AssistantImportRow {
  row: int32;
  sheet: string | null;
  photo: int32 | null;
  line: int32;
  status: AssistantImportRowStatus;
  name: string | null;
  client: AssistantClientPayload | null;
  error: AssistantImportRowError | null;
  errorField: string | null;
  warnings: AssistantImportWarning[];
  uncertainFields: string[];
  existingClientId: ClientId | null;
}

model AssistantBlockImportDraft {
  type: "import_draft";
  draftId: Uuid;
  status: AssistantDraftStatus;
  counts: AssistantImportCounts;
  problems: AssistantImportRow[];
  preview: AssistantImportRow[];
  customFieldLabels: Record<string>;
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

enum AssistantMessageRole { user, assistant }

enum AssistantMessageStatus { processing, completed, failed }

model AssistantMessage {
  id: Uuid;
  role: AssistantMessageRole;
  text: string;
  status: AssistantMessageStatus;
  blocks: AssistantBlock[];
  errorCode: string | null;
  attachments: string[];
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

@format("uuid") scalar UploadId extends string;

model AssistantSendRequest {
  dialogId: Uuid;
  text: string;
  attachments?: UploadId[];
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

@format("uuid") scalar ClientDocId extends string;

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

@format("uuid") scalar AttendanceLabelId extends string;

model AttendanceLabelListRequest {
  includeArchived?: boolean;
}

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

@format("uuid") scalar SessionId extends string;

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
  targetId: Uuid | null;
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

@format("uuid") scalar UserId extends string;

model AuditLogListRequest {
  page?: int32;
  pageSize?: int32;
  actionType?: string | null;
  userId?: UserId | null;
  entityType?: string | null;
  from?: string | null;
  to?: string | null;
}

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

@format("uuid") scalar BranchId extends string;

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

enum UserPermission { CAN_MANAGE_ORG_BALANCE, CAN_VIEW_CLIENT_BALANCE, CAN_ACCEPT_PAYMENTS, CAN_MANAGE_FINANCE, CAN_VIEW_FINANCE, CAN_VIEW_REPORTS, CAN_VIEW_ALL_TASKS, CAN_MANAGE_TASKS, CAN_USE_ASSISTANT, CAN_MANAGE_WIDGETS, CAN_MANAGE_CLIENT_APP }

model AuthMeResponse {
  id: UserId;
  employeeId: EmployeeId;
  username: string;
  name: string;
  avatarId: UploadId | null;
  orgInfo: OrgInfo;
  currentBranch: BranchDetailResponse;
  permissions: UserPermission[];
  emailVerificationPending: boolean;
  demo: boolean;
}

@format("uuid") scalar AuthSessionId extends string;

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

@format("uuid") scalar SaleId extends string;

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
  cashAccountIds?: CashAccountId[];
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

@format("uuid") scalar LedgerTransactionId extends string;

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
  counterCashAccountId: CashAccountId | null;
  counterCashAccountName: string | null;
  canReverse: boolean;
}

model CashJournalRequest {
  from: LocalDate;
  to: LocalDate;
  cashAccountIds?: CashAccountId[];
  articleIds?: CashArticleId[];
  kinds?: LedgerKind[];
  clientId?: ClientId | null;
  employeeId?: EmployeeId | null;
  includeReversed?: boolean;
  limit?: int32;
  offset?: int32;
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
  counterpartyEmployeeId?: EmployeeId | null;
  counterpartyText?: string | null;
  comment?: string | null;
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

enum ChannelProviderSchema { smsc_sms, sms_aero_sms, telegram_bot, twilio_sms }

@format("uuid") scalar OrgId extends string;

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
  groupIds?: GroupId[] | null;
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
  code?: string | null;
  acceptedTermsVersion?: string | null;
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

@format("uuid") scalar MembershipId extends string;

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

model ClientAppProfileRequest {
  orgId: OrgId;
  clientId: ClientId;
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
}

model ClientAppRequestCodeRequest {
  phone: string;
}

model ClientAppRequestCodeResponse {
  sent: boolean;
  retryAfterSeconds: int64;
  termsVersion: string;
}

model ClientAppScheduleRequest {
  orgId: OrgId;
  clientId: ClientId;
  weekOf?: LocalDate | null;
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

@format("uuid") scalar ClientAppSessionId extends string;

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

model ClientAppVisitsRequest {
  orgId: OrgId;
  clientId: ClientId;
  monthOf?: LocalDate | null;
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

model ClientAttendanceRequest {
  clientId: ClientId;
  from: LocalDate;
  to: LocalDate;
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

@format("uuid") scalar ClientContactId extends string;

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

model ClientChannelsRequest {
  clientId: ClientId;
}

model ClientChannelsResponse {
  channels: ClientChannelSchema[];
}

model ClientContactInputInput {
  type: ContactType;
  value: string;
  label?: string | null;
  isPrimary?: boolean;
}

model ClientDebtSchema {
  saleId: SaleId;
  soldOn: LocalDate;
  debt: Money;
}

model ClientDetailRequest {
  id: ClientId;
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

@format("uuid") scalar LeadSourceId extends string;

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
  document: UploadResponse | null;
  pendingDocument: UploadResponse | null;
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
  avatarId: UploadId | null;
  birthday: LocalDate | null;
  gender: Gender;
  groups: ClientGroup[];
  balance: Money;
  docs: ClientDoc[];
  leadSourceId: LeadSourceId | null;
  customFields: CustomFieldValue[];
  contacts: ClientContactSchema[];
  state: ClientState;
  medicalCertificate: MedicalCertificateSchema | null;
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
  genderMapping?: Record<Gender>;
  leadSourceMapping?: Record<LeadSourceAction>;
  dateFormat?: string | null;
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
  errors: string[];
}

model ClientImportCommitResponse {
  totalRows: int32;
  imported: int32;
  skipped: int32;
  rows: ClientImportCommitResponseRowResult[];
  createdLeadSources: ClientImportCommitResponseCreatedLeadSource[];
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
  avatarId: UploadId | null;
  birthday: LocalDate | null;
  gender: Gender;
  groups: ClientGroup[];
  balance: Money;
  customFields: CustomFieldValue[];
  contacts: ClientContactSchema[];
  state: ClientState;
  memberships: ClientListMembership[];
  unpaidSessions: int32;
  medicalCertificate: MedicalCertificateStateSchema | null;
  medicalCertificatePending: boolean;
}

enum ClientSortField { NAME, BALANCE, BIRTHDAY, NEXT_BIRTHDAY, MEDICAL_CERTIFICATE }

enum SortDirectionSchema { Asc, Desc }

model ClientSort {
  field: ClientSortField;
  direction?: SortDirectionSchema;
}

enum MedicalCertificateFilter { MISSING, EXPIRING, EXPIRED, PENDING }

model DateRange {
  from: LocalDate;
  to: LocalDate;
}

model ClientListRequest {
  name?: string | null;
  archived?: boolean;
  limit?: int32;
  offset?: int32;
  sortField?: ClientSortField;
  sortDirection?: SortDirectionSchema;
  gender?: Gender | null;
  hasDebt?: boolean;
  noGroup?: boolean;
  groupId?: GroupId | null;
  birthday?: DateRange | null;
  sort?: ClientSort[] | null;
  medicalCertificate?: MedicalCertificateFilter | null;
}

model ClientListResponse {
  clients: ClientListItem[];
  total: int32;
}

@format("uuid") scalar ClientNoteId extends string;

model ClientNoteSchema {
  id: ClientNoteId;
  text: ClientNoteText;
  author: PerformedBy;
  createdAt: Instant;
  updatedAt: Instant | null;
}

model ClientNotesListRequest {
  clientId: ClientId;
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
  sort: SortStateSchema | null;
}

model ClientsDisplaySettings {
  columns: string[];
  sort: SortStateSchema | null;
  savedViews: SavedViewSchema[];
}

model SavedViewSchemaInput {
  id: string;
  name: string;
  filterJson: JsonValue;
  sort?: SortStateSchema | null;
}

model ClientsDisplaySettingsInput {
  columns?: string[];
  sort?: SortStateSchema | null;
  savedViews?: SavedViewSchemaInput[];
}

model CloseMembershipRequest {
  membershipId: MembershipId;
}

enum CloseMode { MANUAL, ON_LAST_SESSION, ON_EXPIRY }

enum CloseReason { MANUAL, LAST_SESSION, EXPIRY }

model CompleteSessionRequest {
  sessionId: SessionId;
}

model ConfirmEmailRequest {
  token: string;
}

enum EmailConfirmationStatus { confirmed, already_confirmed }

model ConfirmEmailResponse {
  status: EmailConfirmationStatus;
}

model ConversationRequest {
  clientId: ClientId;
}

@format("uuid") scalar MessageId extends string;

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
  avatarId?: UploadId | null;
  birthday?: LocalDate | null;
  gender: Gender;
  leadSourceId?: LeadSourceId | null;
  customFields?: CustomFieldValue[];
  contacts?: ClientContactInputInput[];
}

@format("uuid") scalar DisciplineId extends string;

model CreateDisciplineRequest {
  id: DisciplineId;
  name: NonBlankName;
}

model CreateEmployeeRequest {
  id: EmployeeId;
  name: NonBlankName;
  phoneNo?: string | null;
  email?: string | null;
  avatarId?: UploadId | null;
  roleIds?: Uuid[];
  grantedPermissions?: UserPermission[];
  revokedPermissions?: UserPermission[];
  allBranchesAccess?: boolean;
  branchIds?: BranchId[];
}

@format("uuid") scalar HallId extends string;

model CreateHallRequest {
  id: HallId;
  name: NonBlankName;
}

model CreateLeadSourceRequest {
  id: LeadSourceId;
  name: NonBlankName;
  description?: string;
}

model CreateRoleRequest {
  id: Uuid;
  name: NonBlankName;
  permissions: UserPermission[];
}

model PaymentInput {
  cash?: CashPaymentInput[];
  fromAdvance?: Money | null;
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
  payment?: PaymentInput | null;
}

@format("uuid") scalar ScheduleWidgetId extends string;

model CreateScheduleWidgetRequest {
  id: ScheduleWidgetId;
  name: NonBlankName;
  enabled?: boolean;
  horizon?: WidgetHorizon;
  showCoaches?: boolean;
  showHall?: boolean;
  showDisciplines?: boolean;
  excludedGroupIds?: GroupId[];
}

model CreateSessionRequest {
  id: SessionId;
  groupId: GroupId;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hallId: HallId;
  employeeIds: EmployeeId[];
  notes?: string | null;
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
  assigneeId?: EmployeeId | null;
}

model CustomFieldDefinitionBoolean {
  fieldType: "boolean";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
}

model CustomFieldDefinitionDate {
  fieldType: "date";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
}

model CustomFieldDefinitionEmail {
  fieldType: "email";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
}

model CustomFieldDefinitionNumber {
  fieldType: "number";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
  minValue: int64 | null;
  maxValue: int64 | null;
}

model CustomFieldDefinitionPhone {
  fieldType: "phone";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
}

model CustomFieldDefinitionSelect {
  fieldType: "select";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
  options: string[];
}

model CustomFieldDefinitionText {
  fieldType: "text";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
  minLength: int32 | null;
  maxLength: int32 | null;
}

model CustomFieldDefinitionUrl {
  fieldType: "url";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired: boolean;
  isSearchable: boolean;
  isSortable: boolean;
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

model CustomFieldDefinitionBooleanInput {
  fieldType: "boolean";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
}

model CustomFieldDefinitionDateInput {
  fieldType: "date";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
}

model CustomFieldDefinitionEmailInput {
  fieldType: "email";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
}

model CustomFieldDefinitionNumberInput {
  fieldType: "number";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
  minValue?: int64 | null;
  maxValue?: int64 | null;
}

model CustomFieldDefinitionPhoneInput {
  fieldType: "phone";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
}

model CustomFieldDefinitionSelectInput {
  fieldType: "select";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
  options?: string[];
}

model CustomFieldDefinitionTextInput {
  fieldType: "text";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
  minLength?: int32 | null;
  maxLength?: int32 | null;
}

model CustomFieldDefinitionUrlInput {
  fieldType: "url";
  fieldKey: CustomFieldKey;
  label: string;
  isRequired?: boolean;
  isSearchable?: boolean;
  isSortable?: boolean;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "fieldType" })
union CustomFieldDefinitionInput {
  boolean: CustomFieldDefinitionBooleanInput,
  date: CustomFieldDefinitionDateInput,
  email: CustomFieldDefinitionEmailInput,
  number: CustomFieldDefinitionNumberInput,
  phone: CustomFieldDefinitionPhoneInput,
  select: CustomFieldDefinitionSelectInput,
  text: CustomFieldDefinitionTextInput,
  url: CustomFieldDefinitionUrlInput,
}

model CustomFieldsListRequest {
  entityType: string;
}

@format("uuid") scalar DashboardWidgetId extends string;

model DashboardWidgetBirthdays {
  type: "birthdays";
  id: DashboardWidgetId;
  title: string | null;
  window: BirthdayWindow;
  limit: int32;
}

model DashboardWidgetDebtors {
  type: "debtors";
  id: DashboardWidgetId;
  title: string | null;
  limit: int32;
}

model DashboardWidgetSessions {
  type: "sessions";
  id: DashboardWidgetId;
  title: string | null;
}

model DashboardWidgetUnclosedSessions {
  type: "unclosedSessions";
  id: DashboardWidgetId;
  title: string | null;
  limit: int32;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union DashboardWidget {
  birthdays: DashboardWidgetBirthdays,
  debtors: DashboardWidgetDebtors,
  sessions: DashboardWidgetSessions,
  unclosedSessions: DashboardWidgetUnclosedSessions,
}

model DashboardSettings {
  widgets: DashboardWidget[];
  layout: DashboardWidgetId[];
}

model DashboardWidgetBirthdaysInput {
  type: "birthdays";
  id: DashboardWidgetId;
  title?: string | null;
  window?: BirthdayWindow;
  limit?: int32;
}

model DashboardWidgetDebtorsInput {
  type: "debtors";
  id: DashboardWidgetId;
  title?: string | null;
  limit?: int32;
}

model DashboardWidgetSessionsInput {
  type: "sessions";
  id: DashboardWidgetId;
  title?: string | null;
}

model DashboardWidgetUnclosedSessionsInput {
  type: "unclosedSessions";
  id: DashboardWidgetId;
  title?: string | null;
  limit?: int32;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union DashboardWidgetInput {
  birthdays: DashboardWidgetBirthdaysInput,
  debtors: DashboardWidgetDebtorsInput,
  sessions: DashboardWidgetSessionsInput,
  unclosedSessions: DashboardWidgetUnclosedSessionsInput,
}

model DashboardSettingsInput {
  widgets?: DashboardWidgetInput[];
  layout?: DashboardWidgetId[];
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
  columns: string[];
  sort: SortStateSchema | null;
  savedViews: SavedViewSchema[];
}

model GroupsDisplaySettings {
  columns: string[];
  sort: SortStateSchema | null;
  savedViews: SavedViewSchema[];
}

model TasksDisplaySettings {
  columns: string[];
  sort: SortStateSchema | null;
  savedViews: SavedViewSchema[];
}

model DisplaySettings {
  clients: ClientsDisplaySettings;
  groups: GroupsDisplaySettings;
  employees: EmployeesDisplaySettings;
  tasks: TasksDisplaySettings;
  dashboard: DashboardSettings;
}

model EmployeesDisplaySettingsInput {
  columns?: string[];
  sort?: SortStateSchema | null;
  savedViews?: SavedViewSchemaInput[];
}

model GroupsDisplaySettingsInput {
  columns?: string[];
  sort?: SortStateSchema | null;
  savedViews?: SavedViewSchemaInput[];
}

model TasksDisplaySettingsInput {
  columns?: string[];
  sort?: SortStateSchema | null;
  savedViews?: SavedViewSchemaInput[];
}

model DisplaySettingsInput {
  clients?: ClientsDisplaySettingsInput;
  groups?: GroupsDisplaySettingsInput;
  employees?: EmployeesDisplaySettingsInput;
  tasks?: TasksDisplaySettingsInput;
  dashboard?: DashboardSettingsInput;
}

model EditClientNoteRequest {
  noteId: ClientNoteId;
  text: ClientNoteText;
}

model EditClientRequest {
  id: ClientId;
  name: NonBlankName;
  avatarId?: UploadId | null;
  birthday?: LocalDate | null;
  gender: Gender;
  leadSourceId?: LeadSourceId | null;
  customFields?: CustomFieldValue[];
  contacts?: ClientContactInputInput[];
}

model EditGroupRequest {
  id: GroupId;
  name: NonBlankName;
  disciplineIds?: DisciplineId[];
  employeeIds?: EmployeeId[];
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

model EmployeeDetailRequest {
  id: EmployeeId;
}

model EmployeeRole {
  id: Uuid;
  name: string;
}

model EmployeeDetailResponse {
  id: EmployeeId;
  name: string;
  avatarId: UploadId | null;
  isOwner: boolean;
  status: EmployeeAccessStatus;
  lastSeenAt: Instant | null;
  online: boolean;
  joinedAt: Instant;
  roles: EmployeeRole[];
  phoneNo: string | null;
  email: string | null;
  grantedPermissions: UserPermission[];
  revokedPermissions: UserPermission[];
  allBranchesAccess: boolean;
  branchIds: BranchId[];
}

model EmployeeListItem {
  id: EmployeeId;
  name: string;
  avatarId: UploadId | null;
  isOwner: boolean;
  status: EmployeeAccessStatus;
  lastSeenAt: Instant | null;
  online: boolean;
  joinedAt: Instant;
  roles: EmployeeRole[];
  phoneNo: string | null;
  email: string | null;
}

model EmployeeListResponse {
  employees: EmployeeListItem[];
  total: int32;
}

model EmployeeSessionsRequest {
  employeeId: EmployeeId;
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
  fields: FieldError[] | null;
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

model GroupAttendanceRequest {
  groupId: GroupId;
  from: LocalDate;
  to: LocalDate;
}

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
  disciplineIds?: DisciplineId[];
  employeeIds?: EmployeeId[];
  shownInWidgets?: boolean;
}

model GroupDetailRequest {
  id: GroupId;
}

model GroupDiscipline {
  id: DisciplineId;
  name: string;
}

model GroupEmployee {
  id: EmployeeId;
  name: string;
  avatarId: UploadId | null;
}

model Validity {
  from: LocalDate;
  to: LocalDate | null;
}

model ScheduleSlot {
  dayOfWeek: DayOfWeek;
  startAt: LocalTime;
  endAt: LocalTime;
  hallId: HallId;
  hallName: string | null;
  validity: Validity | null;
}

model GroupDetailResponse {
  id: GroupId;
  name: string;
  schedule: ScheduleSlot[];
  scheduleChangeAt: LocalDate | null;
  disciplines: GroupDiscipline[];
  employees: GroupEmployee[];
  shownInWidgets: boolean;
}

model GroupListItem {
  id: GroupId;
  name: string;
  schedule: ScheduleSlot[];
  scheduleChangeAt: LocalDate | null;
  employees: GroupEmployee[];
}

model GroupListRequest {
  name?: string | null;
  disciplineIds?: DisciplineId[];
  employeeIds?: EmployeeId[];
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

model GroupRosterRequest {
  groupId: GroupId;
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

model GroupSessionsRequest {
  groupId: GroupId;
  from: LocalDate;
  to: LocalDate;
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

@format("uuid") scalar InboundReceiptId extends string;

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

model InboxListRequest {
  filter?: InboxFilterSchema;
  limit?: int32;
  offset?: int32;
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
  activateOn?: LocalDate | null;
  activationDeadline?: LocalDate | null;
  closeMode: CloseMode;
  payment?: PaymentInput | null;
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
  labelIds?: AttendanceLabelId[];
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

model MembershipHistoryEntrySchema {
  id: Uuid;
  occurredAt: Instant;
  actorId: EmployeeId | null;
  actorName: string | null;
  event: MembershipEventSchema;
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

model NotificationSubjectSchemaNone {
  type: "none";
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union NotificationSubjectSchema {
  client: NotificationSubjectSchemaClient,
  group: NotificationSubjectSchemaGroup,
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

model NotificationsRequest {
  isRead?: boolean | null;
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
  comment?: string | null;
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
  comment?: string | null;
}

model PublicScheduleRequest {
  key: string;
  from?: LocalDate | null;
  to?: LocalDate | null;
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

enum ReportCompareMode {
  DAYS_BEFORE: "days-before",
  MONTH_BEFORE: "month-before",
}

enum ReportPeriodKind {
  MONTH: "month",
  LAST_MONTH: "last-month",
  LAST_30_DAYS: "30d",
  QUARTER: "quarter",
  CUSTOM: "custom",
}

model ReportFilter {
  period?: ReportPeriodKind;
  from?: LocalDate | null;
  to?: LocalDate | null;
  compare?: ReportCompareMode;
  branchId?: BranchId | null;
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
  filter?: ReportFilter;
  format?: ExportFormat;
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

enum ResendEmailStatus { queued, already_confirmed, rate_limited }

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
  cashAccountId?: CashAccountId | null;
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

@format("uuid") scalar SaleItemId extends string;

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
  branchId?: BranchId | null;
  openingBalance?: Money | null;
  openingOn?: LocalDate | null;
}

model SaveCashArticleRequest {
  id: CashArticleId;
  name: string;
  direction: CashDirection;
  parentId?: CashArticleId | null;
  isGroup?: boolean;
}

model SaveCustomFieldsRequest {
  entityType: string;
  fields: CustomFieldDefinitionInput[];
}

model ScheduleDisciplineSchema {
  id: DisciplineId;
  name: string;
}

model ScheduleListRequest {
  from: LocalDate;
  to: LocalDate;
  disciplineIds?: DisciplineId[];
  hallIds?: HallId[];
  employeeIds?: EmployeeId[];
  groupIds?: GroupId[];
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

model ValidityInput {
  from: LocalDate;
  to?: LocalDate | null;
}

model ScheduleSlotInput {
  dayOfWeek: DayOfWeek;
  startAt: LocalTime;
  endAt: LocalTime;
  hallId: HallId;
  hallName?: string | null;
  validity?: ValidityInput | null;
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
  contactId?: ClientContactId | null;
}

model SessionDebitPreviewRequest {
  sessionId: SessionId;
}

model SessionDebitPreviewResponse {
  participants: ParticipantDebitSchema[];
}

model SessionDetailRequest {
  id: SessionId;
}

model SessionDetailResponse {
  id: SessionId;
  groupId: GroupId;
  groupName: string;
  date: LocalDate;
  startTime: LocalTime;
  endTime: LocalTime;
  hallId: HallId;
  status: string;
  isManual: boolean;
  isRescheduled: boolean;
  notes: string | null;
  employeeIds: EmployeeId[];
  isEmployeeAssignmentOverridden: boolean;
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

model SessionJournalRequest {
  sessionId: SessionId;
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
  effectiveFrom?: LocalDate | null;
  slots?: ScheduleSlotInput[];
}

model SetMedicalCertificateRequest {
  clientId: ClientId;
  validUntil: LocalDate;
  uploadId?: UploadId | null;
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
  timezone: string;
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

model SwitchBranchRequest {
  branchId: BranchId;
}

model TariffPlanListRequest {
  includeArchived?: boolean;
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
  onlyMine?: boolean;
  statuses?: TaskStatus[];
  dueDateFrom?: Instant | null;
  dueDateTo?: Instant | null;
  clientId?: ClientId | null;
  searchText?: string | null;
  limit?: int32;
  offset?: int32;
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
  comment?: string | null;
}

model TransferCashRequest {
  fromCashAccountId: CashAccountId;
  toCashAccountId: CashAccountId;
  amount: Money;
  occurredOn: LocalDate;
  comment?: string | null;
}

model TriageMessageSchema {
  id: InboundReceiptId;
  body: string;
  receivedAt: string;
}

model TriageChatMessagesResponse {
  messages: TriageMessageSchema[];
}

model TriageChatRequest {
  integrationId: ChannelIntegrationId;
  address: string;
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

model UnclosedSessionsRequest {
  limit?: int32;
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
  phoneNo?: string | null;
  email?: string | null;
  avatarId?: UploadId | null;
  roleIds?: Uuid[];
  grantedPermissions?: UserPermission[];
  revokedPermissions?: UserPermission[];
  allBranchesAccess?: boolean;
  branchIds?: BranchId[];
}

model UpdateHallRequest {
  id: HallId;
  name: NonBlankName;
}

model UpdateLeadSourceRequest {
  id: LeadSourceId;
  name: NonBlankName;
  description?: string;
}

model UpdateMedicalCertificateSettingsRequest {
  enabled: boolean;
}

model UpdateMeRequest {
  name: NonBlankName;
  avatarId?: UploadId | null;
}

model UpdateOrgSettingsRequest {
  name: NonBlankName;
  timezone: string;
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

model UploadInfoRequest {
  id: UploadId;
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

namespace Crm {
  interface Assistant {
    @route("/assistant/dialogs/create") @post dialogsCreate(): AssistantDialogResponse | BadRequest;
    @route("/assistant/dialogs/current") @get dialogsCurrent(): AssistantDialogResponse | BadRequest;
    @route("/assistant/drafts/confirm") @post draftsConfirm(@bodyRoot body: AssistantConfirmRequest): AssistantConfirmResponse | BadRequest;
    @route("/assistant/imports/confirm") @post importsConfirm(@bodyRoot body: AssistantImportConfirmRequest): AssistantImportConfirmResponse | BadRequest;
    @route("/assistant/messages/send") @post messagesSend(@bodyRoot body: AssistantSendRequest): AssistantDialogResponse | BadRequest;
    @route("/assistant/settings") @get settings(): AssistantSettingsResponse | BadRequest;
    @route("/assistant/settings/update") @post settingsUpdate(@bodyRoot body: AssistantSettingsRequest): AssistantSettingsResponse | BadRequest;
    @route("/assistant/status") @get status(): AssistantStatusResponse | BadRequest;
  }

  interface Attendance {
    @route("/attendance/client") @get client(@query clientId: ClientId, @query from: LocalDate, @query to: LocalDate): ClientAttendanceResponse | BadRequest;
    @route("/attendance/group") @get group(@query groupId: GroupId, @query from: LocalDate, @query to: LocalDate): GroupAttendanceResponse | BadRequest;
    @route("/sessions/complete") @post complete(@bodyRoot body: CompleteSessionRequest): SessionJournalResponse | BadRequest;
    @route("/sessions/debit-preview") @get debitPreview(@query sessionId: SessionId): SessionDebitPreviewResponse | BadRequest;
    @route("/sessions/journal") @get journal(@query sessionId: SessionId): SessionJournalResponse | BadRequest;
    @route("/sessions/journal/add-participant") @post journalAddParticipant(@bodyRoot body: JournalParticipantRequest): SessionJournalResponse | BadRequest;
    @route("/sessions/journal/mark") @post journalMark(@bodyRoot body: MarkAttendanceRequest): SessionJournalResponse | BadRequest;
    @route("/sessions/journal/mark-remaining-absent") @post journalMarkRemainingAbsent(@bodyRoot body: MarkRemainingAbsentRequest): SessionJournalResponse | BadRequest;
    @route("/sessions/journal/remove-participant") @post journalRemoveParticipant(@bodyRoot body: JournalParticipantRequest): SessionJournalResponse | BadRequest;
  }

  interface AttendanceLabels {
    @route("/attendance-labels/archive") @post archive(@bodyRoot body: AttendanceLabelRequest): void | BadRequest;
    @route("/attendance-labels/create") @post create(@bodyRoot body: CreateAttendanceLabelRequest): void | BadRequest;
    @route("/attendance-labels/list") @get list(@query includeArchived?: boolean): AttendanceLabelListResponse | BadRequest;
    @route("/attendance-labels/restore") @post restore(@bodyRoot body: AttendanceLabelRequest): void | BadRequest;
    @route("/attendance-labels/update") @post update(@bodyRoot body: UpdateAttendanceLabelRequest): void | BadRequest;
  }

  interface Audit {
    @route("/audit/log") @get log(@query page?: int32, @query pageSize?: int32, @query actionType?: string | null, @query userId?: UserId | null, @query entityType?: string | null, @query from?: string | null, @query to?: string | null): AuditLogListResponse | BadRequest;
    @route("/audit/log/users") @get logUsers(): AuditLogUsersResponse | BadRequest;
  }

  interface Auth {
    @route("/auth/branches") @post branches(@bodyRoot body: AuthBranchesRequest): AuthBranchesResponse | BadRequest;
    @route("/auth/confirm-email") @post confirmEmail(@bodyRoot body: ConfirmEmailRequest): ConfirmEmailResponse | BadRequest;
    @route("/auth/forgot-password") @post forgotPassword(@bodyRoot body: ForgotPasswordRequest): void | BadRequest;
    @route("/auth/login") @post login(@bodyRoot body: LoginRequest): LoginResponse | BadRequest;
    @route("/auth/logout") @post logout(): void | BadRequest;
    @route("/auth/my-branches") @get myBranches(): AuthBranchesResponse | BadRequest;
    @route("/auth/refresh-token") @post refreshToken(): LoginResponse | BadRequest;
    @route("/auth/reset-password") @post resetPassword(@bodyRoot body: ResetPasswordRequest): void | BadRequest;
    @route("/auth/sessions") @get sessions(): SessionListResponse | BadRequest;
    @route("/auth/sessions/terminate") @post sessionsTerminate(@bodyRoot body: TerminateSessionRequest): void | BadRequest;
    @route("/auth/sessions/terminate-others") @post sessionsTerminateOthers(): void | BadRequest;
    @route("/auth/sign-up") @post signUp(@bodyRoot body: SignUpRequest): LoginResponse | BadRequest;
    @route("/auth/switch-branch") @post switchBranch(@bodyRoot body: SwitchBranchRequest): LoginResponse | BadRequest;
  }

  interface Branches {
    @route("/branches/create") @post create(@bodyRoot body: BranchCreateRequest): void | BadRequest;
    @route("/branches/delete") @post delete(@bodyRoot body: DeleteBranchRequest): void | BadRequest;
    @route("/branches/list") @get list(): BranchListResponse | BadRequest;
    @route("/branches/update") @post update(@bodyRoot body: BranchUpdateRequest): void | BadRequest;
  }

  interface CashAccounts {
    @route("/finance/cash-accounts") @post list(): CashAccountBalancesResponse | BadRequest;
    @route("/finance/cash-accounts/archive") @post archive(@bodyRoot body: ArchiveCashAccountRequest): void | BadRequest;
    @route("/finance/cash-accounts/save") @post save(@bodyRoot body: SaveCashAccountRequest): void | BadRequest;
  }

  interface CashArticles {
    @route("/finance/cash-articles") @post list(): CashArticlesResponse | BadRequest;
    @route("/finance/cash-articles/archive") @post archive(@bodyRoot body: ArchiveCashArticleRequest): void | BadRequest;
    @route("/finance/cash-articles/save") @post save(@bodyRoot body: SaveCashArticleRequest): void | BadRequest;
  }

  interface Channels {
    @route("/channels/create") @post create(@bodyRoot body: CreateChannelIntegrationRequest): void | BadRequest;
    @route("/channels/delete") @post delete(@bodyRoot body: DeleteChannelIntegrationRequest): void | BadRequest;
    @route("/channels/list") @get list(): ChannelListResponse | BadRequest;
    @route("/channels/set-enabled") @post setEnabled(@bodyRoot body: SetChannelEnabledRequest): void | BadRequest;
    @route("/channels/update") @post update(@bodyRoot body: UpdateChannelIntegrationRequest): void | BadRequest;
  }

  interface Checkout {
    @route("/checkout/yookassa") @post yookassa(@bodyRoot body: YookassaWebhook): void | BadRequest;
  }

  interface ClientAppAdmin {
    @route("/client-app-admin/bulk-invite") @post bulkInvite(@bodyRoot body: ClientAppBulkInviteRequest): ClientAppBulkInviteResponse | BadRequest;
    @route("/client-app-admin/client") @get client(@query clientId: ClientId): ClientAppClientAccessResponse | BadRequest;
    @route("/client-app-admin/disable") @post disable(@bodyRoot body: ClientAppPhoneRequest): void | BadRequest;
    @route("/client-app-admin/invite") @post invite(@bodyRoot body: ClientAppClientRequest): ClientAppInviteResponse | BadRequest;
    @route("/client-app-admin/invite-preview") @post invitePreview(@bodyRoot body: ClientAppBulkInviteRequest): ClientAppInvitePreviewResponse | BadRequest;
    @route("/client-app-admin/remind") @post remind(@bodyRoot body: ClientAppPhoneRequest): ClientAppInviteResponse | BadRequest;
    @route("/client-app-admin/set-enabled") @post setEnabled(@bodyRoot body: SetClientAppEnabledRequest): ClientAppSettingsResponse | BadRequest;
    @route("/client-app-admin/settings") @get settings(): ClientAppSettingsResponse | BadRequest;
  }

  interface ClientImport {
    @route("/clients/import/commit") @post commit(@bodyRoot body: ClientImportCommitRequest): ClientImportCommitResponse | BadRequest;
    @route("/clients/import/parse") @post parse(@bodyRoot body: ClientImportParseRequest): ClientImportParseResponse | BadRequest;
  }

  interface ClientNotes {
    @route("/clients/notes/add") @post add(@bodyRoot body: AddClientNoteRequest): ClientNotesListResponse | BadRequest;
    @route("/clients/notes/delete") @post delete(@bodyRoot body: DeleteClientNoteRequest): ClientNotesListResponse | BadRequest;
    @route("/clients/notes/edit") @post edit(@bodyRoot body: EditClientNoteRequest): ClientNotesListResponse | BadRequest;
    @route("/clients/notes/list") @get list(@query clientId: ClientId): ClientNotesListResponse | BadRequest;
  }

  interface Clients {
    @route("/clients/add-to-group") @post addToGroup(@bodyRoot body: AddClientsToGroupRequest): void | BadRequest;
    @route("/clients/add-to-groups") @post addToGroups(@bodyRoot body: AddClientToGroupsRequest): void | BadRequest;
    @route("/clients/archive") @post archive(@bodyRoot body: ArchiveClientRequest): void | BadRequest;
    @route("/clients/create") @post create(@bodyRoot body: CreateClientRequest): ClientDetailResponse | BadRequest;
    @route("/clients/detail") @get detail(@query id: ClientId): ClientDetailResponse | BadRequest;
    @route("/clients/docs/attach") @post docsAttach(@bodyRoot body: AttachClientDocRequest): void | BadRequest;
    @route("/clients/docs/delete") @post docsDelete(@bodyRoot body: DeleteClientDocRequest): void | BadRequest;
    @route("/clients/docs/rename") @post docsRename(@bodyRoot body: RenameClientDocRequest): void | BadRequest;
    @route("/clients/edit") @post edit(@bodyRoot body: EditClientRequest): ClientDetailResponse | BadRequest;
    @route("/clients/export") @post export(@bodyRoot body: ClientExportRequest): { @header contentType: "application/octet-stream"; @body body: bytes } | BadRequest;
    @route("/clients/list") @post list(@bodyRoot body: ClientListRequest): ClientListResponse | BadRequest;
    @route("/clients/medical-certificate/clear") @post medicalCertificateClear(@bodyRoot body: MedicalCertificateClientRequest): void | BadRequest;
    @route("/clients/medical-certificate/confirm") @post medicalCertificateConfirm(@bodyRoot body: ConfirmMedicalCertificateRequest): void | BadRequest;
    @route("/clients/medical-certificate/reject") @post medicalCertificateReject(@bodyRoot body: MedicalCertificateClientRequest): void | BadRequest;
    @route("/clients/medical-certificate/set") @post medicalCertificateSet(@bodyRoot body: SetMedicalCertificateRequest): void | BadRequest;
    @route("/clients/remove-from-group") @post removeFromGroup(@bodyRoot body: RemoveClientFromGroupRequest): void | BadRequest;
    @route("/clients/restore") @post restore(@bodyRoot body: RestoreClientRequest): void | BadRequest;
    @route("/clients/unpaid-sessions") @post unpaidSessions(@bodyRoot body: ClientUnpaidSessionsRequest): UnpaidSessionsResponse | BadRequest;
  }

  interface CustomFields {
    @route("/custom-fields/list") @get list(@query entityType: string): CustomFieldDefinition[] | BadRequest;
    @route("/custom-fields/save") @post save(@bodyRoot body: SaveCustomFieldsRequest): CustomFieldDefinition[] | BadRequest;
  }

  interface Disciplines {
    @route("/disciplines/create") @post create(@bodyRoot body: CreateDisciplineRequest): void | BadRequest;
    @route("/disciplines/delete") @post delete(@bodyRoot body: DeleteDisciplineRequest): void | BadRequest;
    @route("/disciplines/list") @get list(): DisciplineListResponse | BadRequest;
    @route("/disciplines/update") @post update(@bodyRoot body: UpdateDisciplineRequest): void | BadRequest;
  }

  interface UserDisplaySettings {
    @route("/display-settings") @get get(): DisplaySettings | BadRequest;
    @route("/display-settings/update") @post update(@bodyRoot body: DisplaySettingsInput): DisplaySettings | BadRequest;
  }

  interface Employees {
    @route("/employees/block") @post block(@bodyRoot body: BlockEmployeeRequest): void | BadRequest;
    @route("/employees/create") @post create(@bodyRoot body: CreateEmployeeRequest): EmployeeListItem | BadRequest;
    @route("/employees/detail") @get detail(@query id: EmployeeId): EmployeeDetailResponse | BadRequest;
    @route("/employees/list") @get list(): EmployeeListResponse | BadRequest;
    @route("/employees/send-access") @post sendAccess(@bodyRoot body: SendEmployeeAccessRequest): void | BadRequest;
    @route("/employees/sessions") @get sessions(@query employeeId: EmployeeId): SessionListResponse | BadRequest;
    @route("/employees/sessions/terminate") @post sessionsTerminate(@bodyRoot body: TerminateEmployeeSessionRequest): void | BadRequest;
    @route("/employees/unblock") @post unblock(@bodyRoot body: UnblockEmployeeRequest): void | BadRequest;
    @route("/employees/update") @post update(@bodyRoot body: UpdateEmployeeRequest): void | BadRequest;
  }

  interface Finance {
    @route("/finance/advance/adjust") @post advanceAdjust(@bodyRoot body: AdjustAdvanceRequest): void | BadRequest;
    @route("/finance/advance/payout") @post advancePayout(@bodyRoot body: PayoutAdvanceRequest): void | BadRequest;
    @route("/finance/advance/top-up") @post advanceTopUp(@bodyRoot body: TopUpAdvanceRequest): void | BadRequest;
    @route("/finance/cash-flow") @post cashFlow(@bodyRoot body: CashFlowReportRequest): CashFlowReportResponse | BadRequest;
    @route("/finance/cash-flow/export") @post cashFlowExport(@bodyRoot body: CashFlowReportRequest): { @header contentType: "application/octet-stream"; @body body: bytes } | BadRequest;
    @route("/finance/client-ledger") @post clientLedger(@bodyRoot body: ClientLedgerRequest): ClientLedgerResponse | BadRequest;
    @route("/finance/client-payment-options") @post clientPaymentOptions(@bodyRoot body: ClientLedgerRequest): ClientLedgerResponse | BadRequest;
    @route("/finance/expense") @post expense(@bodyRoot body: CashOperationRequest): void | BadRequest;
    @route("/finance/income") @post income(@bodyRoot body: CashOperationRequest): void | BadRequest;
    @route("/finance/journal") @post journal(@bodyRoot body: CashJournalRequest): CashJournalResponse | BadRequest;
    @route("/finance/journal/export") @post journalExport(@bodyRoot body: CashJournalRequest): { @header contentType: "application/octet-stream"; @body body: bytes } | BadRequest;
    @route("/finance/operations/reverse") @post operationsReverse(@bodyRoot body: ReverseTransactionRequest): void | BadRequest;
    @route("/finance/payments/reverse") @post paymentsReverse(@bodyRoot body: ReverseTransactionRequest): void | BadRequest;
    @route("/finance/transfer") @post transfer(@bodyRoot body: TransferCashRequest): void | BadRequest;
  }

  interface Groups {
    @route("/groups/create") @post create(@bodyRoot body: GroupCreateRequest): GroupDetailResponse | BadRequest;
    @route("/groups/detail") @get detail(@query id: GroupId): GroupDetailResponse | BadRequest;
    @route("/groups/edit") @post edit(@bodyRoot body: EditGroupRequest): GroupDetailResponse | BadRequest;
    @route("/groups/list") @post list(@bodyRoot body: GroupListRequest): GroupListResponse | BadRequest;
    @route("/groups/list-for-select") @get listForSelect(): GroupSelectItem[] | BadRequest;
    @route("/groups/roster") @get roster(@query groupId: GroupId): GroupRosterResponse | BadRequest;
    @route("/groups/sessions") @get sessions(@query groupId: GroupId, @query from: LocalDate, @query to: LocalDate): GroupSessionsResponse | BadRequest;
    @route("/groups/set-disciplines") @post setDisciplines(@bodyRoot body: SetGroupDisciplinesRequest): void | BadRequest;
    @route("/groups/set-employees") @post setEmployees(@bodyRoot body: SetGroupEmployeesRequest): void | BadRequest;
    @route("/groups/set-schedule") @post setSchedule(@bodyRoot body: SetGroupScheduleRequest): GroupDetailResponse | BadRequest;
  }

  interface Halls {
    @route("/halls/create") @post create(@bodyRoot body: CreateHallRequest): void | BadRequest;
    @route("/halls/delete") @post delete(@bodyRoot body: DeleteHallRequest): void | BadRequest;
    @route("/halls/list") @get list(): HallListResponse | BadRequest;
    @route("/halls/update") @post update(@bodyRoot body: UpdateHallRequest): void | BadRequest;
  }

  interface Home {
    @route("/home/today-sessions") @get todaySessions(): TodaySessionsResponse | BadRequest;
    @route("/home/unclosed-sessions") @get unclosedSessions(@query limit?: int32): UnclosedSessionsResponse | BadRequest;
  }

  interface LeadSources {
    @route("/lead-sources/create") @post create(@bodyRoot body: CreateLeadSourceRequest): void | BadRequest;
    @route("/lead-sources/delete") @post delete(@bodyRoot body: DeleteLeadSourceRequest): void | BadRequest;
    @route("/lead-sources/list") @get list(): LeadSourceListResponse | BadRequest;
    @route("/lead-sources/update") @post update(@bodyRoot body: UpdateLeadSourceRequest): void | BadRequest;
  }

  interface Memberships {
    @route("/memberships/close") @post close(@bodyRoot body: CloseMembershipRequest): void | BadRequest;
    @route("/memberships/extend") @post extend(@bodyRoot body: ExtendMembershipRequest): void | BadRequest;
    @route("/memberships/freeze") @post freeze(@bodyRoot body: FreezeMembershipRequest): void | BadRequest;
    @route("/memberships/history") @post history(@bodyRoot body: MembershipHistoryRequest): MembershipHistoryResponse | BadRequest;
    @route("/memberships/issue") @post issue(@bodyRoot body: IssueMembershipRequest): void | BadRequest;
    @route("/memberships/list") @post list(@bodyRoot body: MembershipListRequest): MembershipListResponse | BadRequest;
    @route("/memberships/repay-debt") @post repayDebt(@bodyRoot body: RepayDebtRequest): void | BadRequest;
    @route("/memberships/revoke") @post revoke(@bodyRoot body: RevokeMembershipRequest): void | BadRequest;
    @route("/memberships/unfreeze") @post unfreeze(@bodyRoot body: UnfreezeMembershipRequest): void | BadRequest;
    @route("/memberships/unpaid-sessions") @post unpaidSessions(@bodyRoot body: UnpaidSessionsRequest): UnpaidSessionsResponse | BadRequest;
  }

  interface Messaging {
    @route("/messaging/channels") @get channels(@query clientId: ClientId): ClientChannelsResponse | BadRequest;
    @route("/messaging/conversation") @get conversation(@query clientId: ClientId): ConversationResponse | BadRequest;
    @route("/messaging/conversation/read") @post conversationRead(@bodyRoot body: MarkConversationReadRequest): void | BadRequest;
    @route("/messaging/inbox/counter") @get inboxCounter(): InboxCounterResponse | BadRequest;
    @route("/messaging/inbox/list") @get inboxList(@query filter?: InboxFilterSchema, @query limit?: int32, @query offset?: int32): InboxListResponse | BadRequest;
    @route("/messaging/send") @post send(@bodyRoot body: SendMessageRequest): ConversationResponse | BadRequest;
    @route("/messaging/triage/assign") @post triageAssign(@bodyRoot body: AssignChatRequest): void | BadRequest;
    @route("/messaging/triage/chat") @get triageChat(@query integrationId: ChannelIntegrationId, @query address: string): TriageChatMessagesResponse | BadRequest;
  }

  interface Notifications {
    @route("/notifications") @get list(@query isRead?: boolean | null): NotificationsResponse | BadRequest;
    @route("/notifications/mark-all-read") @post markAllRead(): void | BadRequest;
    @route("/notifications/mark-as-read") @post markAsRead(@bodyRoot body: MarkNotificationsReadRequest): void | BadRequest;
  }

  interface Org {
    @route("/org/attendance-control") @get attendanceControl(): AttendanceControlSettingsResponse | BadRequest;
    @route("/org/attendance-control/update") @post attendanceControlUpdate(@bodyRoot body: UpdateAttendanceControlSettingsRequest): AttendanceControlSettingsResponse | BadRequest;
    @route("/org/client-card") @get clientCard(): ClientCardSectionsResponse | BadRequest;
    @route("/org/client-card/update") @post clientCardUpdate(@bodyRoot body: UpdateClientCardSectionsRequest): ClientCardSectionsResponse | BadRequest;
    @route("/org/medical-certificates") @get medicalCertificates(): MedicalCertificateSettingsResponse | BadRequest;
    @route("/org/medical-certificates/update") @post medicalCertificatesUpdate(@bodyRoot body: UpdateMedicalCertificateSettingsRequest): MedicalCertificateSettingsResponse | BadRequest;
    @route("/org/settings") @get settings(): OrgSettingsResponse | BadRequest;
    @route("/org/settings/update") @post settingsUpdate(@bodyRoot body: UpdateOrgSettingsRequest): OrgSettingsResponse | BadRequest;
  }

  interface OrgBalance {
    @route("/org-balance/detail") @get detail(): OrgBalanceDetailResponse | BadRequest;
  }

  interface Payments {
    @route("/payments/initiate") @post initiate(@bodyRoot body: InitiatePaymentRequest): PaymentUrlResponse | BadRequest;
  }

  interface Profile {
    @route("/auth/me") @get get(): AuthMeResponse | BadRequest;
    @route("/auth/me/change-password") @post changePassword(@bodyRoot body: ChangePasswordRequest): void | BadRequest;
    @route("/auth/me/resend-email-confirmation") @post resendEmailConfirmation(): ResendEmailConfirmationResponse | BadRequest;
    @route("/auth/me/update") @post update(@bodyRoot body: UpdateMeRequest): void | BadRequest;
  }

  interface PublicSchedule {
    @route("/public/schedule-widget") @get scheduleWidget(@query key: string, @query from?: LocalDate | null, @query to?: LocalDate | null): PublicScheduleResponse | BadRequest;
  }

  interface Reports {
    @route("/reports/table") @post table(@bodyRoot body: ReportFilter): ReportsTableResponse | BadRequest;
    @route("/reports/table/export") @post tableExport(@bodyRoot body: ReportsTableExportRequest): { @header contentType: "application/octet-stream"; @body body: bytes } | BadRequest;
  }

  interface Roles {
    @route("/employees/roles") @get list(): RoleListResponse | BadRequest;
    @route("/employees/roles/create") @post create(@bodyRoot body: CreateRoleRequest): RoleItem | BadRequest;
    @route("/employees/roles/update") @post update(@bodyRoot body: UpdateRoleRequest): RoleItem | BadRequest;
  }

  interface Sales {
    @route("/sales/cancel") @post cancel(@bodyRoot body: CancelSaleRequest): void | BadRequest;
    @route("/sales/create") @post create(@bodyRoot body: CreateSaleRequest): void | BadRequest;
    @route("/sales/detail") @post detail(@bodyRoot body: SaleRequest): SaleDetailResponse | BadRequest;
    @route("/sales/pay") @post pay(@bodyRoot body: PaySaleRequest): void | BadRequest;
    @route("/sales/return") @post `return`(@bodyRoot body: ReturnSaleRequest): void | BadRequest;
  }

  interface Schedule {
    @route("/schedule/list") @post list(@bodyRoot body: ScheduleListRequest): ScheduleListResponse | BadRequest;
  }

  interface ScheduleWidgets {
    @route("/schedule-widgets/create") @post create(@bodyRoot body: CreateScheduleWidgetRequest): ScheduleWidgetDetailResponse | BadRequest;
    @route("/schedule-widgets/delete") @post delete(@bodyRoot body: ScheduleWidgetIdRequest): void | BadRequest;
    @route("/schedule-widgets/detail") @get detail(@query id: ScheduleWidgetId): ScheduleWidgetDetailResponse | BadRequest;
    @route("/schedule-widgets/edit") @post edit(@bodyRoot body: EditScheduleWidgetRequest): ScheduleWidgetDetailResponse | BadRequest;
    @route("/schedule-widgets/list") @get list(): ScheduleWidgetListResponse | BadRequest;
    @route("/schedule-widgets/regenerate-key") @post regenerateKey(@bodyRoot body: ScheduleWidgetIdRequest): ScheduleWidgetDetailResponse | BadRequest;
  }

  interface Sessions {
    @route("/sessions/create") @post create(@bodyRoot body: CreateSessionRequest): SessionDetailResponse | BadRequest;
    @route("/sessions/detail") @get detail(@query id: SessionId): SessionDetailResponse | BadRequest;
    @route("/sessions/set-employees") @post setEmployees(@bodyRoot body: SetSessionEmployeesRequest): SessionDetailResponse | BadRequest;
    @route("/sessions/{id}/cancel") @post cancel(@path id: string): void | BadRequest;
    @route("/sessions/{id}/reschedule") @post reschedule(@path id: string, @bodyRoot body: RescheduleSessionRequest): SessionDetailResponse | BadRequest;
  }

  interface SportCatalog {
    @route("/sport-catalog/list") @get list(): SportCatalogResponse | BadRequest;
  }

  interface Tariffs {
    @route("/tariffs/archive") @post archive(@bodyRoot body: ArchiveTariffPlanRequest): void | BadRequest;
    @route("/tariffs/create") @post create(@bodyRoot body: CreateTariffPlanRequest): void | BadRequest;
    @route("/tariffs/list") @post list(@bodyRoot body: TariffPlanListRequest): TariffPlanListResponse | BadRequest;
    @route("/tariffs/update") @post update(@bodyRoot body: UpdateTariffPlanRequest): void | BadRequest;
  }

  interface Tasks {
    @route("/tasks/assign") @post assign(@bodyRoot body: AssignTaskRequest): BulkUpdateTasksResponse | BadRequest;
    @route("/tasks/attach") @post attach(@bodyRoot body: AttachTaskUploadRequest): TaskDetailResponse | BadRequest;
    @route("/tasks/create") @post create(@bodyRoot body: CreateTaskRequest): TaskDetailResponse | BadRequest;
    @route("/tasks/detach") @post detach(@bodyRoot body: DetachTaskUploadRequest): TaskDetailResponse | BadRequest;
    @route("/tasks/detail") @post detail(@bodyRoot body: TaskDetailRequest): TaskDetailResponse | BadRequest;
    @route("/tasks/list") @post list(@bodyRoot body: TaskListRequest): TaskListResponse | BadRequest;
    @route("/tasks/status") @post status(@bodyRoot body: UpdateTaskStatusRequest): BulkUpdateTasksResponse | BadRequest;
    @route("/tasks/unassign") @post unassign(@bodyRoot body: UnassignTaskRequest): BulkUpdateTasksResponse | BadRequest;
    @route("/tasks/update") @post update(@bodyRoot body: UpdateTaskRequest): TaskDetailResponse | BadRequest;
  }

  interface Uploads {
    @route("/upload") @post upload(@header contentType: "multipart/form-data", @multipartBody body: Record<HttpPart<File>>): UploadResponse | BadRequest;
    @route("/upload/info") @get info(@query id: UploadId): UploadResponse | BadRequest;
  }
}

namespace Cabinet {
  interface ClientApp {
    @route("/client-app/absence-notices/cancel") @post absenceNoticesCancel(@bodyRoot body: ClientAppAbsenceNoticeRequest): void | BadRequest;
    @route("/client-app/absence-notices/create") @post absenceNoticesCreate(@bodyRoot body: ClientAppAbsenceNoticeRequest): void | BadRequest;
    @route("/client-app/balance") @get balance(@query orgId: OrgId, @query clientId: ClientId): ClientAppBalanceResponse | BadRequest;
    @route("/client-app/connect") @post connect(@bodyRoot body: ClientAppInvitationRequest): void | BadRequest;
    @route("/client-app/home") @get home(@query orgId: OrgId, @query clientId: ClientId): ClientAppHomeResponse | BadRequest;
    @route("/client-app/invitations") @get invitations(): ClientAppInvitationsResponse | BadRequest;
    @route("/client-app/medical-certificate") @get medicalCertificate(@query orgId: OrgId, @query clientId: ClientId): ClientAppMedicalCertificateResponse | BadRequest;
    @route("/client-app/medical-certificate/upload") @post medicalCertificateUpload(@header contentType: "multipart/form-data", @multipartBody body: Record<HttpPart<File | string>>): void | BadRequest;
    @route("/client-app/memberships") @get memberships(@query orgId: OrgId, @query clientId: ClientId): ClientAppMembershipsResponse | BadRequest;
    @route("/client-app/not-me") @post notMe(@bodyRoot body: ClientAppInvitationRequest): void | BadRequest;
    @route("/client-app/privacy-policy") @get privacyPolicy(): ClientAppDocumentResponse | BadRequest;
    @route("/client-app/profiles") @get profiles(): ClientAppProfilesResponse | BadRequest;
    @route("/client-app/schedule") @get schedule(@query orgId: OrgId, @query clientId: ClientId, @query weekOf?: LocalDate | null): ClientAppScheduleResponse | BadRequest;
    @route("/client-app/visits") @get visits(@query orgId: OrgId, @query clientId: ClientId, @query monthOf?: LocalDate | null): ClientAppVisitsResponse | BadRequest;
  }

  interface ClientAppAuth {
    @route("/client-app/account/delete") @post accountDelete(): void | BadRequest;
    @route("/client-app/auth/login") @post login(@bodyRoot body: ClientAppLoginRequest): void | BadRequest;
    @route("/client-app/auth/logout") @post logout(): void | BadRequest;
    @route("/client-app/auth/mobile/login") @post mobileLogin(@bodyRoot body: ClientAppLoginRequest): ClientAppTokensResponse | BadRequest;
    @route("/client-app/auth/mobile/refresh") @post mobileRefresh(@bodyRoot body: ClientAppRefreshRequest): ClientAppTokensResponse | BadRequest;
    @route("/client-app/auth/refresh") @post refresh(): void | BadRequest;
    @route("/client-app/auth/request-call") @post requestCall(@bodyRoot body: ClientAppRequestCallRequest): ClientAppRequestCallResponse | BadRequest;
    @route("/client-app/auth/request-code") @post requestCode(@bodyRoot body: ClientAppRequestCodeRequest): ClientAppRequestCodeResponse | BadRequest;
    @route("/client-app/sessions") @get sessions(): ClientAppSessionsResponse | BadRequest;
    @route("/client-app/sessions/terminate") @post sessionsTerminate(@bodyRoot body: ClientAppTerminateSessionRequest): void | BadRequest;
    @route("/client-app/sessions/terminate-others") @post sessionsTerminateOthers(): void | BadRequest;
  }
}
