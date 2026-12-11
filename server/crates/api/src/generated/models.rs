// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use athletica_core::customfields::CustomFieldDefinition;
use athletica_core::customfields::CustomFieldValue;
use athletica_core::enums::ActivationMode;
use athletica_core::enums::ActivationReason;
use athletica_core::enums::AttendanceLabelScope;
use athletica_core::enums::AttendancePresence;
use athletica_core::enums::BusinessProcessRunState;
use athletica_core::enums::BusinessProcessStepState;
use athletica_core::enums::CashAccountKind;
use athletica_core::enums::CashDirection;
use athletica_core::enums::ClientAppAccessStatus;
use athletica_core::enums::CloseMode;
use athletica_core::enums::CloseReason;
use athletica_core::enums::ContactType;
use athletica_core::enums::DayOfWeek;
use athletica_core::enums::DurationUnit;
use athletica_core::enums::EndingSoonReason;
use athletica_core::enums::FreezeStatus;
use athletica_core::enums::Gender;
use athletica_core::enums::LedgerKind;
use athletica_core::enums::OrgBalanceOperationType;
use athletica_core::enums::ParticipationKind;
use athletica_core::enums::SaleItemKind;
use athletica_core::enums::SalePaymentState;
use athletica_core::enums::SessionStatus;
use athletica_core::enums::TaskStatus;
use athletica_core::enums::TermPosition;
use athletica_core::enums::UnfreezeReason;
use athletica_core::ids::AttendanceLabelId;
use athletica_core::ids::AuthSessionId;
use athletica_core::ids::BranchId;
use athletica_core::ids::BusinessProcessFailureId;
use athletica_core::ids::BusinessProcessId;
use athletica_core::ids::BusinessProcessNodeId;
use athletica_core::ids::BusinessProcessRunId;
use athletica_core::ids::BusinessProcessStepId;
use athletica_core::ids::BusinessProcessVersionId;
use athletica_core::ids::CashAccountId;
use athletica_core::ids::CashArticleId;
use athletica_core::ids::ChannelIntegrationId;
use athletica_core::ids::ClientAppSessionId;
use athletica_core::ids::ClientContactId;
use athletica_core::ids::ClientDocId;
use athletica_core::ids::ClientId;
use athletica_core::ids::ClientNoteId;
use athletica_core::ids::DashboardWidgetId;
use athletica_core::ids::DisciplineId;
use athletica_core::ids::EmployeeId;
use athletica_core::ids::GroupId;
use athletica_core::ids::HallId;
use athletica_core::ids::InboundReceiptId;
use athletica_core::ids::LeadSourceId;
use athletica_core::ids::LedgerTransactionId;
use athletica_core::ids::MembershipId;
use athletica_core::ids::MessageId;
use athletica_core::ids::NotificationId;
use athletica_core::ids::OrgEmailId;
use athletica_core::ids::OrgId;
use athletica_core::ids::RawUuid;
use athletica_core::ids::SaleId;
use athletica_core::ids::SaleItemId;
use athletica_core::ids::ScheduleWidgetId;
use athletica_core::ids::SessionId;
use athletica_core::ids::TariffPlanId;
use athletica_core::ids::TaskId;
use athletica_core::ids::UploadId;
use athletica_core::ids::UserId;
use athletica_core::money::Currency;
use athletica_core::money::Money;
use athletica_core::period::DateRange;
use athletica_core::period::Validity;
use athletica_core::permissions::UserPermission;
use athletica_core::time::Instant;
use athletica_core::time::LocalDate;
use athletica_core::time::LocalTime;
use athletica_core::values::ClientNoteText;
use athletica_core::values::CustomFieldKey;
use athletica_core::values::NonBlankName;
use athletica_core::values::PositiveInt;
use athletica_core::values::TimeZoneId;
use athletica_core::values::WidgetHorizon;
use indexmap::IndexMap;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub fields: Option<Vec<FieldError>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldError {
    pub name: String,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddClientNoteRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub text: ClientNoteText,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddClientToGroupsRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "groupIds")]
    pub group_ids: Vec<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddClientsToGroupRequest {
    #[serde(rename = "clientIds")]
    pub client_ids: Vec<ClientId>,
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdjustAdvanceRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub amount: Money,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveCashAccountRequest {
    pub id: CashAccountId,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveCashArticleRequest {
    pub id: CashArticleId,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveClientRequest {
    #[serde(rename = "clientIds")]
    pub client_ids: Vec<ClientId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveTariffPlanRequest {
    pub id: TariffPlanId,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignChatRequest {
    #[serde(rename = "integrationId")]
    pub integration_id: ChannelIntegrationId,
    pub address: String,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignTaskRequest {
    #[serde(rename = "taskIds")]
    pub task_ids: Vec<TaskId>,
    #[serde(rename = "assigneeId")]
    pub assignee_id: EmployeeId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantBlockClientCreated {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientContactInput {
    pub r#type: ContactType,
    pub value: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(rename = "isPrimary", default)]
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantClientPayload {
    pub name: String,
    pub gender: Gender,
    #[serde(default)]
    pub birthday: Option<LocalDate>,
    #[serde(default)]
    pub contacts: Vec<ClientContactInput>,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<CustomFieldValue>,
    #[serde(rename = "customFieldLabels", default)]
    pub custom_field_labels: IndexMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantBlockClientDraft {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub payload: AssistantClientPayload,
    pub status: AssistantDraftStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantBlockImportCompleted {
    #[serde(rename = "draftId")]
    pub draft_id: RawUuid,
    pub created: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantImportCounts {
    pub total: i32,
    pub ready: i32,
    pub exists: i32,
    #[serde(rename = "duplicateInFile")]
    pub duplicate_in_file: i32,
    #[serde(rename = "possibleDuplicate")]
    pub possible_duplicate: i32,
    pub error: i32,
    pub warnings: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantImportRow {
    pub row: i32,
    #[serde(default)]
    pub sheet: Option<String>,
    #[serde(default)]
    pub photo: Option<i32>,
    pub line: i32,
    pub status: AssistantImportRowStatus,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub client: Option<AssistantClientPayload>,
    #[serde(default)]
    pub error: Option<AssistantImportRowError>,
    #[serde(rename = "errorField", default)]
    pub error_field: Option<String>,
    #[serde(default)]
    pub warnings: Vec<AssistantImportWarning>,
    #[serde(rename = "uncertainFields", default)]
    pub uncertain_fields: Vec<String>,
    #[serde(rename = "existingClientId", default)]
    pub existing_client_id: Option<ClientId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantBlockImportDraft {
    #[serde(rename = "draftId")]
    pub draft_id: RawUuid,
    pub status: AssistantDraftStatus,
    pub counts: AssistantImportCounts,
    pub problems: Vec<AssistantImportRow>,
    pub preview: Vec<AssistantImportRow>,
    #[serde(rename = "customFieldLabels", default)]
    pub custom_field_labels: IndexMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantConfirmRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantConfirmResponse {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantMessage {
    pub id: RawUuid,
    pub role: AssistantMessageRole,
    pub text: String,
    pub status: AssistantMessageStatus,
    #[serde(default)]
    pub blocks: Vec<AssistantBlock>,
    #[serde(rename = "errorCode", default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub attachments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantDialogResponse {
    pub id: RawUuid,
    pub messages: Vec<AssistantMessage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantImportConfirmRequest {
    #[serde(rename = "draftId")]
    pub draft_id: RawUuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantImportConfirmResponse {
    pub created: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantSendRequest {
    #[serde(rename = "dialogId")]
    pub dialog_id: RawUuid,
    pub text: String,
    #[serde(default)]
    pub attachments: Vec<UploadId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantSettingsRequest {
    pub enabled: bool,
    #[serde(rename = "dailyMessageLimit")]
    pub daily_message_limit: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantSettingsResponse {
    pub available: bool,
    pub enabled: bool,
    #[serde(rename = "dailyMessageLimit")]
    pub daily_message_limit: i32,
    #[serde(rename = "acceptedMessages")]
    pub accepted_messages: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantStatusResponse {
    pub available: bool,
    pub enabled: bool,
    pub permitted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttachClientDocRequest {
    #[serde(rename = "docId")]
    pub doc_id: ClientDocId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "uploadId")]
    pub upload_id: UploadId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttachTaskUploadRequest {
    #[serde(rename = "taskId")]
    pub task_id: TaskId,
    #[serde(rename = "uploadId")]
    pub upload_id: UploadId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttendanceControlSettingsResponse {
    #[serde(rename = "overdueTaskEnabled")]
    pub overdue_task_enabled: bool,
    #[serde(rename = "overdueTaskDelayMinutes")]
    pub overdue_task_delay_minutes: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttendanceLabelSchema {
    pub id: AttendanceLabelId,
    pub name: String,
    pub scope: AttendanceLabelScope,
    pub position: i32,
    #[serde(rename = "isArchived")]
    pub is_archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttendanceLabelListResponse {
    pub labels: Vec<AttendanceLabelSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttendanceLabelRequest {
    pub id: AttendanceLabelId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttendanceMarkSchema {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    pub presence: AttendancePresence,
    pub labels: Vec<AttendanceLabelSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttendanceSessionSchema {
    pub id: SessionId,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogSubject {
    pub r#type: String,
    pub id: RawUuid,
    pub title: String,
    #[serde(rename = "isAvailable")]
    pub is_available: bool,
    #[serde(rename = "targetId", default)]
    pub target_id: Option<RawUuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogItem {
    pub id: RawUuid,
    #[serde(rename = "userId", deserialize_with = "Option::deserialize")]
    pub user_id: Option<RawUuid>,
    pub username: String,
    #[serde(rename = "actionType")]
    pub action_type: String,
    pub description: String,
    #[serde(rename = "entityType", deserialize_with = "Option::deserialize")]
    pub entity_type: Option<String>,
    #[serde(rename = "entityId", deserialize_with = "Option::deserialize")]
    pub entity_id: Option<RawUuid>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub subject: Option<AuditLogSubject>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub data: Option<String>,
    #[serde(rename = "ipAddress", deserialize_with = "Option::deserialize")]
    pub ip_address: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogListResponse {
    pub items: Vec<AuditLogItem>,
    pub total: i64,
    pub page: i32,
    #[serde(rename = "pageSize")]
    pub page_size: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogUser {
    pub id: UserId,
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogUsersResponse {
    pub items: Vec<AuditLogUser>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthBranchesRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchDetailResponse {
    pub id: BranchId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthBranchesResponse {
    pub branches: Vec<BranchDetailResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrgInfo {
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub balance: Option<Money>,
    pub timezone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthMeResponse {
    pub id: UserId,
    #[serde(rename = "employeeId")]
    pub employee_id: EmployeeId,
    pub username: String,
    pub name: String,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(rename = "orgInfo")]
    pub org_info: OrgInfo,
    #[serde(rename = "currentBranch")]
    pub current_branch: BranchDetailResponse,
    #[serde(default)]
    pub permissions: Vec<UserPermission>,
    #[serde(rename = "emailVerificationPending", default)]
    pub email_verification_pending: bool,
    #[serde(default)]
    pub demo: bool,
    #[serde(rename = "isOwner", default)]
    pub is_owner: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockEmployeeRequest {
    #[serde(rename = "employeeId")]
    pub employee_id: EmployeeId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchCreateRequest {
    pub id: BranchId,
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchListResponse {
    pub branches: Vec<BranchDetailResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchUpdateRequest {
    pub id: BranchId,
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BulkUpdateTasksResponse {
    pub updated: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CancelSaleRequest {
    #[serde(rename = "saleId")]
    pub sale_id: SaleId,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashAccountSchema {
    pub id: CashAccountId,
    pub name: String,
    pub kind: CashAccountKind,
    #[serde(rename = "branchId", deserialize_with = "Option::deserialize")]
    pub branch_id: Option<BranchId>,
    pub archived: bool,
    pub balance: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashAccountBalancesResponse {
    pub accounts: Vec<CashAccountSchema>,
    pub total: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashArticleSchema {
    pub id: CashArticleId,
    pub name: String,
    pub direction: CashDirection,
    #[serde(rename = "parentId", deserialize_with = "Option::deserialize")]
    pub parent_id: Option<CashArticleId>,
    #[serde(rename = "isGroup")]
    pub is_group: bool,
    #[serde(rename = "systemCode", deserialize_with = "Option::deserialize")]
    pub system_code: Option<String>,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashArticlesResponse {
    pub articles: Vec<CashArticleSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashFlowReportRequest {
    pub from: LocalDate,
    pub to: LocalDate,
    #[serde(rename = "cashAccountIds", default)]
    pub cash_account_ids: Vec<CashAccountId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashFlowRow {
    #[serde(rename = "articleId", deserialize_with = "Option::deserialize")]
    pub article_id: Option<CashArticleId>,
    pub name: String,
    #[serde(rename = "parentId", deserialize_with = "Option::deserialize")]
    pub parent_id: Option<CashArticleId>,
    #[serde(rename = "parentName", deserialize_with = "Option::deserialize")]
    pub parent_name: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub direction: Option<CashDirection>,
    pub kind: String,
    pub amounts: Vec<Money>,
    pub total: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashFlowReportResponse {
    pub months: Vec<String>,
    pub rows: Vec<CashFlowRow>,
    pub opening: Money,
    pub closing: Money,
    pub receipts: Money,
    pub expenses: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerformedBy {
    pub id: RawUuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashJournalEntry {
    pub id: LedgerTransactionId,
    pub kind: LedgerKind,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    #[serde(rename = "cashAccountId")]
    pub cash_account_id: CashAccountId,
    #[serde(rename = "cashAccountName")]
    pub cash_account_name: String,
    #[serde(rename = "articleId", deserialize_with = "Option::deserialize")]
    pub article_id: Option<CashArticleId>,
    #[serde(rename = "articleName", deserialize_with = "Option::deserialize")]
    pub article_name: Option<String>,
    pub amount: Money,
    #[serde(rename = "clientId", deserialize_with = "Option::deserialize")]
    pub client_id: Option<ClientId>,
    #[serde(rename = "clientName", deserialize_with = "Option::deserialize")]
    pub client_name: Option<String>,
    #[serde(rename = "saleId", deserialize_with = "Option::deserialize")]
    pub sale_id: Option<SaleId>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub counterparty: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub comment: Option<String>,
    #[serde(rename = "performedBy", deserialize_with = "Option::deserialize")]
    pub performed_by: Option<PerformedBy>,
    pub reversed: bool,
    #[serde(rename = "reversalReason", deserialize_with = "Option::deserialize")]
    pub reversal_reason: Option<String>,
    #[serde(rename = "reversedBy", deserialize_with = "Option::deserialize")]
    pub reversed_by: Option<PerformedBy>,
    #[serde(rename = "counterCashAccountId", default)]
    pub counter_cash_account_id: Option<CashAccountId>,
    #[serde(rename = "counterCashAccountName", default)]
    pub counter_cash_account_name: Option<String>,
    #[serde(rename = "canReverse", default)]
    pub can_reverse: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashJournalRequest {
    pub from: LocalDate,
    pub to: LocalDate,
    #[serde(rename = "cashAccountIds", default)]
    pub cash_account_ids: Vec<CashAccountId>,
    #[serde(rename = "articleIds", default)]
    pub article_ids: Vec<CashArticleId>,
    #[serde(default)]
    pub kinds: Vec<LedgerKind>,
    #[serde(rename = "clientId", default)]
    pub client_id: Option<ClientId>,
    #[serde(rename = "employeeId", default)]
    pub employee_id: Option<EmployeeId>,
    #[serde(rename = "includeReversed", default = "default_cash_journal_request_include_reversed")]
    pub include_reversed: bool,
    #[serde(default = "default_cash_journal_request_limit")]
    pub limit: i32,
    #[serde(default)]
    pub offset: i32,
}

fn default_cash_journal_request_include_reversed() -> bool {
    true
}

fn default_cash_journal_request_limit() -> i32 {
    50
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashJournalResponse {
    pub entries: Vec<CashJournalEntry>,
    pub count: i32,
    pub receipts: Money,
    pub expenses: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashOperationRequest {
    #[serde(rename = "cashAccountId")]
    pub cash_account_id: CashAccountId,
    #[serde(rename = "articleId")]
    pub article_id: CashArticleId,
    pub amount: Money,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    #[serde(rename = "counterpartyEmployeeId", default)]
    pub counterparty_employee_id: Option<EmployeeId>,
    #[serde(rename = "counterpartyText", default)]
    pub counterparty_text: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CashPaymentInput {
    #[serde(rename = "cashAccountId")]
    pub cash_account_id: CashAccountId,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    #[serde(rename = "oldPassword")]
    pub old_password: String,
    #[serde(rename = "newPassword")]
    pub new_password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelConfigChangeSmsAeroSms {
    pub email: String,
    #[serde(rename = "apiKey", deserialize_with = "Option::deserialize")]
    pub api_key: Option<String>,
    pub sign: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelConfigChangeSmscSms {
    pub login: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub password: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelConfigChangeTelegramBot {
    #[serde(rename = "botToken", deserialize_with = "Option::deserialize")]
    pub bot_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelConfigChangeTwilioSms {
    #[serde(rename = "accountSid")]
    pub account_sid: String,
    #[serde(rename = "authToken", deserialize_with = "Option::deserialize")]
    pub auth_token: Option<String>,
    pub from: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelSettingsSchemaSmsAeroSms {
    pub email: String,
    pub sign: String,
    #[serde(rename = "apiKeyMask")]
    pub api_key_mask: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelSettingsSchemaSmscSms {
    pub login: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelSettingsSchemaTelegramBot {
    #[serde(rename = "tokenMask")]
    pub token_mask: String,
    #[serde(rename = "botUsername")]
    pub bot_username: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelSettingsSchemaTwilioSms {
    #[serde(rename = "accountSid")]
    pub account_sid: String,
    #[serde(rename = "authTokenMask")]
    pub auth_token_mask: String,
    pub from: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelShareSchema {
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelIntegrationSchema {
    pub id: ChannelIntegrationId,
    pub name: String,
    pub settings: ChannelSettingsSchema,
    pub enabled: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub share: Option<ChannelShareSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelListResponse {
    pub channels: Vec<ChannelIntegrationSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppAbsenceNoticeRequest {
    #[serde(rename = "orgId")]
    pub org_id: OrgId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppBalanceEntrySchema {
    pub id: LedgerTransactionId,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    pub kind: LedgerKind,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppBalanceResponse {
    pub balance: Money,
    #[serde(rename = "unpaidSessions")]
    pub unpaid_sessions: i32,
    pub entries: Vec<ClientAppBalanceEntrySchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppBulkInviteRequest {
    #[serde(rename = "groupIds", default)]
    pub group_ids: Option<Vec<GroupId>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppBulkInviteResponse {
    pub invited: i32,
    pub notified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppPhoneAccessSchema {
    pub phone: String,
    pub status: ClientAppAccessStatus,
    #[serde(rename = "invitedAt", deserialize_with = "Option::deserialize")]
    pub invited_at: Option<Instant>,
    #[serde(rename = "inviteChannel", deserialize_with = "Option::deserialize")]
    pub invite_channel: Option<String>,
    #[serde(rename = "statusChangedAt", deserialize_with = "Option::deserialize")]
    pub status_changed_at: Option<Instant>,
    #[serde(rename = "lastSeenAt", deserialize_with = "Option::deserialize")]
    pub last_seen_at: Option<Instant>,
    #[serde(rename = "remindAvailableAt", deserialize_with = "Option::deserialize")]
    pub remind_available_at: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppClientAccessResponse {
    pub enabled: bool,
    pub phones: Vec<ClientAppPhoneAccessSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppClientRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppHomeResponse {
    #[serde(rename = "clientName")]
    pub client_name: String,
    #[serde(rename = "orgName")]
    pub org_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppInvitationRequest {
    #[serde(rename = "orgId")]
    pub org_id: OrgId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppInvitationSchema {
    #[serde(rename = "orgId")]
    pub org_id: OrgId,
    #[serde(rename = "orgName")]
    pub org_name: String,
    #[serde(rename = "invitedAt")]
    pub invited_at: Instant,
    #[serde(rename = "clientCount")]
    pub client_count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppInvitationsResponse {
    pub invitations: Vec<ClientAppInvitationSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppInvitePreviewResponse {
    pub ready: i32,
    #[serde(rename = "withoutPhone")]
    pub without_phone: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppInviteResponse {
    pub notified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppLoginRequest {
    pub phone: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(rename = "acceptedTermsVersion", default)]
    pub accepted_terms_version: Option<String>,
    #[serde(rename = "callSecret", default)]
    pub call_secret: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppMembershipDebitSchema {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "sessionDate")]
    pub session_date: LocalDate,
    #[serde(rename = "groupName", deserialize_with = "Option::deserialize")]
    pub group_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppMembershipFreezeSchema {
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppMembershipSchema {
    pub id: MembershipId,
    pub name: String,
    pub state: ClientAppMembershipState,
    #[serde(rename = "sessionsTotal", deserialize_with = "Option::deserialize")]
    pub sessions_total: Option<i32>,
    #[serde(rename = "sessionsRemaining", deserialize_with = "Option::deserialize")]
    pub sessions_remaining: Option<i32>,
    #[serde(rename = "startDate", deserialize_with = "Option::deserialize")]
    pub start_date: Option<LocalDate>,
    #[serde(rename = "endDate", deserialize_with = "Option::deserialize")]
    pub end_date: Option<LocalDate>,
    #[serde(rename = "activateOn", deserialize_with = "Option::deserialize")]
    pub activate_on: Option<LocalDate>,
    #[serde(rename = "endingSoon")]
    pub ending_soon: Vec<EndingSoonReason>,
    pub ended: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub freeze: Option<ClientAppMembershipFreezeSchema>,
    #[serde(rename = "closedOn", deserialize_with = "Option::deserialize")]
    pub closed_on: Option<LocalDate>,
    pub debits: Vec<ClientAppMembershipDebitSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppMembershipsResponse {
    pub memberships: Vec<ClientAppMembershipSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppMovedFromSchema {
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppPhoneRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppProfileSchema {
    #[serde(rename = "orgId")]
    pub org_id: OrgId,
    #[serde(rename = "orgName")]
    pub org_name: String,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "clientName")]
    pub client_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppProfilesResponse {
    pub profiles: Vec<ClientAppProfileSchema>,
    #[serde(rename = "newInvitations")]
    pub new_invitations: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppRefreshRequest {
    #[serde(rename = "refreshToken")]
    pub refresh_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppRequestCallRequest {
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppRequestCallResponse {
    pub started: bool,
    #[serde(rename = "retryAfterSeconds")]
    pub retry_after_seconds: i64,
    #[serde(rename = "callPhone", deserialize_with = "Option::deserialize")]
    pub call_phone: Option<String>,
    #[serde(rename = "callPhoneHtml", deserialize_with = "Option::deserialize")]
    pub call_phone_html: Option<String>,
    #[serde(rename = "expiresInSeconds")]
    pub expires_in_seconds: i64,
    #[serde(rename = "termsVersion")]
    pub terms_version: String,
    #[serde(rename = "callSecret", deserialize_with = "Option::deserialize")]
    pub call_secret: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppRequestCodeRequest {
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppRequestCodeResponse {
    pub sent: bool,
    #[serde(rename = "retryAfterSeconds")]
    pub retry_after_seconds: i64,
    #[serde(rename = "termsVersion")]
    pub terms_version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppScheduleSessionSchema {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    #[serde(rename = "groupName", deserialize_with = "Option::deserialize")]
    pub group_name: Option<String>,
    #[serde(rename = "hallName")]
    pub hall_name: String,
    pub coaches: Vec<String>,
    pub status: SessionStatus,
    #[serde(rename = "movedFrom", deserialize_with = "Option::deserialize")]
    pub moved_from: Option<ClientAppMovedFromSchema>,
    #[serde(rename = "hasStarted")]
    pub has_started: bool,
    #[serde(rename = "absenceNoticeAt", deserialize_with = "Option::deserialize")]
    pub absence_notice_at: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppScheduleResponse {
    #[serde(rename = "weekStart")]
    pub week_start: LocalDate,
    pub today: LocalDate,
    pub sessions: Vec<ClientAppScheduleSessionSchema>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next: Option<ClientAppScheduleSessionSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppSessionSchema {
    pub id: ClientAppSessionId,
    #[serde(deserialize_with = "Option::deserialize")]
    pub browser: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub os: Option<String>,
    pub platform: DevicePlatform,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ip: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    #[serde(rename = "lastSeenAt")]
    pub last_seen_at: Instant,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppSessionsResponse {
    pub sessions: Vec<ClientAppSessionSchema>,
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppSettingsResponse {
    pub enabled: bool,
    #[serde(rename = "loginSuspended")]
    pub login_suspended: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppTerminateSessionRequest {
    #[serde(rename = "sessionId")]
    pub session_id: ClientAppSessionId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppTokensResponse {
    #[serde(rename = "accessToken")]
    pub access_token: String,
    #[serde(rename = "refreshToken")]
    pub refresh_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppVisitSchema {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "groupName", deserialize_with = "Option::deserialize")]
    pub group_name: Option<String>,
    pub presence: AttendancePresence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppVisitsResponse {
    #[serde(rename = "monthStart")]
    pub month_start: LocalDate,
    pub visits: Vec<ClientAppVisitSchema>,
    #[serde(rename = "presentCount")]
    pub present_count: i32,
    pub planned: Vec<LocalDate>,
    pub today: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleGroupSchema {
    pub id: GroupId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAttendanceItemSchema {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    pub group: ScheduleGroupSchema,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    pub presence: AttendancePresence,
    pub labels: Vec<AttendanceLabelSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAttendanceResponse {
    pub items: Vec<ClientAttendanceItemSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientCardSectionsResponse {
    pub tasks: bool,
    pub notes: bool,
    pub chat: bool,
    pub documents: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientContactSchema {
    pub id: ClientContactId,
    pub r#type: ContactType,
    pub value: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub label: Option<String>,
    #[serde(rename = "isPrimary")]
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientChannelSchema {
    pub id: ChannelIntegrationId,
    pub name: String,
    pub provider: ChannelProviderSchema,
    pub available: bool,
    pub contacts: Vec<ClientContactSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientChannelsResponse {
    pub channels: Vec<ClientChannelSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientDebtSchema {
    #[serde(rename = "saleId")]
    pub sale_id: SaleId,
    #[serde(rename = "soldOn")]
    pub sold_on: LocalDate,
    pub debt: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientDoc {
    pub id: ClientDocId,
    #[serde(rename = "uploadId")]
    pub upload_id: UploadId,
    pub name: String,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientGroup {
    pub id: GroupId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MedicalCertificateStateSchemaExpired {
    pub until: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MedicalCertificateStateSchemaMissing {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MedicalCertificateStateSchemaValid {
    pub until: LocalDate,
    #[serde(rename = "expiringSoon")]
    pub expiring_soon: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UploadResponse {
    pub id: UploadId,
    pub url: String,
    #[serde(rename = "originalName")]
    pub original_name: String,
    #[serde(rename = "contentType")]
    pub content_type: String,
    #[serde(rename = "sizeBytes")]
    pub size_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MedicalCertificateSchema {
    pub state: MedicalCertificateStateSchema,
    #[serde(default)]
    pub document: Option<UploadResponse>,
    #[serde(rename = "pendingDocument", default)]
    pub pending_document: Option<UploadResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppMedicalCertificateResponse {
    #[serde(deserialize_with = "Option::deserialize")]
    pub certificate: Option<MedicalCertificateSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientAppDocumentResponse {
    pub markdown: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientDetailResponse {
    pub id: ClientId,
    pub name: String,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(default)]
    pub birthday: Option<LocalDate>,
    pub gender: Gender,
    pub groups: Vec<ClientGroup>,
    pub balance: Money,
    pub docs: Vec<ClientDoc>,
    #[serde(rename = "leadSourceId", default)]
    pub lead_source_id: Option<LeadSourceId>,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<CustomFieldValue>,
    #[serde(default)]
    pub contacts: Vec<ClientContactSchema>,
    #[serde(default = "default_client_detail_response_state")]
    pub state: ClientState,
    #[serde(rename = "medicalCertificate", default)]
    pub medical_certificate: Option<MedicalCertificateSchema>,
}

fn default_client_detail_response_state() -> ClientState {
    ClientState::Active
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientExportRequest {
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetBalance {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetBirthday {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetCustomField {
    pub key: CustomFieldKey,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetGender {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetLeadSource {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetName {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportTargetSkip {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnMapping {
    #[serde(rename = "sourceColumn")]
    pub source_column: String,
    pub target: ImportTarget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadSourceActionCreateNew {
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadSourceActionSkip {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadSourceActionUseExisting {
    pub id: LeadSourceId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientImportCommitRequest {
    #[serde(rename = "uploadId")]
    pub upload_id: UploadId,
    #[serde(rename = "columnMapping")]
    pub column_mapping: Vec<ColumnMapping>,
    #[serde(rename = "defaultGender")]
    pub default_gender: Gender,
    #[serde(rename = "genderMapping", default)]
    pub gender_mapping: IndexMap<String, Gender>,
    #[serde(rename = "leadSourceMapping", default)]
    pub lead_source_mapping: IndexMap<String, LeadSourceAction>,
    #[serde(rename = "dateFormat", default)]
    pub date_format: Option<String>,
    #[serde(rename = "dryRun")]
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientImportCommitResponseCreatedLeadSource {
    pub id: LeadSourceId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientImportCommitResponseRowResult {
    #[serde(rename = "rowNumber")]
    pub row_number: i32,
    pub status: ClientImportCommitResponseStatus,
    #[serde(default)]
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientImportCommitResponse {
    #[serde(rename = "totalRows")]
    pub total_rows: i32,
    pub imported: i32,
    pub skipped: i32,
    pub rows: Vec<ClientImportCommitResponseRowResult>,
    #[serde(rename = "createdLeadSources", default)]
    pub created_lead_sources: Vec<ClientImportCommitResponseCreatedLeadSource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientImportParseRequest {
    #[serde(rename = "uploadId")]
    pub upload_id: UploadId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientImportParseResponse {
    #[serde(rename = "originalName")]
    pub original_name: String,
    #[serde(rename = "totalRows")]
    pub total_rows: i32,
    pub columns: Vec<String>,
    #[serde(rename = "sampleRows")]
    pub sample_rows: Vec<Vec<Option<String>>>,
    #[serde(rename = "uniqueValuesPerColumn")]
    pub unique_values_per_column: IndexMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientLedgerEntry {
    pub id: LedgerTransactionId,
    pub kind: LedgerKind,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    pub amount: Money,
    #[serde(rename = "balanceAfter")]
    pub balance_after: Money,
    #[serde(rename = "fromAdvance")]
    pub from_advance: Money,
    #[serde(rename = "performedBy", deserialize_with = "Option::deserialize")]
    pub performed_by: Option<PerformedBy>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub comment: Option<String>,
    #[serde(rename = "saleId", deserialize_with = "Option::deserialize")]
    pub sale_id: Option<SaleId>,
    pub reversed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientLedgerRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientLedgerResponse {
    pub balance: Money,
    pub advance: Money,
    pub debt: Money,
    pub entries: Vec<ClientLedgerEntry>,
    #[serde(rename = "salesWithDebt")]
    pub sales_with_debt: Vec<ClientDebtSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientListMembershipStateActive {
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    #[serde(rename = "termPosition")]
    pub term_position: TermPosition,
    #[serde(rename = "endingSoon")]
    pub ending_soon: Vec<EndingSoonReason>,
    #[serde(rename = "closePending")]
    pub close_pending: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientListMembershipStateInactive {
    #[serde(rename = "activationMode")]
    pub activation_mode: ActivationMode,
    #[serde(rename = "activateOn", deserialize_with = "Option::deserialize")]
    pub activate_on: Option<LocalDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientListMembership {
    pub id: MembershipId,
    pub name: String,
    #[serde(rename = "sessionsTotal", deserialize_with = "Option::deserialize")]
    pub sessions_total: Option<i32>,
    #[serde(rename = "sessionsRemaining", deserialize_with = "Option::deserialize")]
    pub sessions_remaining: Option<i32>,
    pub state: ClientListMembershipState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientListItem {
    pub id: ClientId,
    pub name: String,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(default)]
    pub birthday: Option<LocalDate>,
    pub gender: Gender,
    pub groups: Vec<ClientGroup>,
    pub balance: Money,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<CustomFieldValue>,
    #[serde(default)]
    pub contacts: Vec<ClientContactSchema>,
    #[serde(default = "default_client_list_item_state")]
    pub state: ClientState,
    pub memberships: Vec<ClientListMembership>,
    #[serde(rename = "unpaidSessions")]
    pub unpaid_sessions: i32,
    #[serde(rename = "medicalCertificate", default)]
    pub medical_certificate: Option<MedicalCertificateStateSchema>,
    #[serde(rename = "medicalCertificatePending", default)]
    pub medical_certificate_pending: bool,
}

fn default_client_list_item_state() -> ClientState {
    ClientState::Active
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientSort {
    pub field: ClientSortField,
    #[serde(default = "default_client_sort_direction")]
    pub direction: SortDirectionSchema,
}

fn default_client_sort_direction() -> SortDirectionSchema {
    SortDirectionSchema::Asc
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientListRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default = "default_client_list_request_limit")]
    pub limit: i32,
    #[serde(default)]
    pub offset: i32,
    #[serde(rename = "sortField", default = "default_client_list_request_sort_field")]
    pub sort_field: ClientSortField,
    #[serde(rename = "sortDirection", default = "default_client_list_request_sort_direction")]
    pub sort_direction: SortDirectionSchema,
    #[serde(default)]
    pub gender: Option<Gender>,
    #[serde(rename = "hasDebt", default)]
    pub has_debt: bool,
    #[serde(rename = "noGroup", default)]
    pub no_group: bool,
    #[serde(rename = "groupId", default)]
    pub group_id: Option<GroupId>,
    #[serde(default)]
    pub birthday: Option<DateRange>,
    #[serde(default)]
    pub sort: Option<Vec<ClientSort>>,
    #[serde(rename = "medicalCertificate", default)]
    pub medical_certificate: Option<MedicalCertificateFilter>,
}

fn default_client_list_request_limit() -> i32 {
    50
}

fn default_client_list_request_sort_field() -> ClientSortField {
    ClientSortField::Name
}

fn default_client_list_request_sort_direction() -> SortDirectionSchema {
    SortDirectionSchema::Asc
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientListResponse {
    pub clients: Vec<ClientListItem>,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientNoteSchema {
    pub id: ClientNoteId,
    pub text: ClientNoteText,
    pub author: PerformedBy,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    #[serde(rename = "updatedAt", deserialize_with = "Option::deserialize")]
    pub updated_at: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientNotesListResponse {
    pub notes: Vec<ClientNoteSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientUnpaidSessionsRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortStateSchema {
    #[serde(rename = "columnId")]
    pub column_id: String,
    pub direction: SortDirectionSchema,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedViewSchema {
    pub id: String,
    pub name: String,
    #[serde(rename = "filterJson")]
    pub filter_json: Value,
    #[serde(default)]
    pub sort: Option<SortStateSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientsDisplaySettings {
    #[serde(default = "default_clients_display_settings_columns")]
    pub columns: Vec<String>,
    #[serde(default)]
    pub sort: Option<SortStateSchema>,
    #[serde(rename = "savedViews", default)]
    pub saved_views: Vec<SavedViewSchema>,
}

impl Default for ClientsDisplaySettings {
    fn default() -> Self {
        Self {
            columns: vec![String::from("groups"), String::from("memberships"), String::from("balance")],
            sort: None,
            saved_views: Vec::new(),
        }
    }
}

fn default_clients_display_settings_columns() -> Vec<String> {
    vec![String::from("groups"), String::from("memberships"), String::from("balance")]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloseMembershipRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompleteSessionRequest {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfirmEmailRequest {
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfirmEmailResponse {
    pub status: EmailConfirmationStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageSchemaInbound {
    pub id: MessageId,
    pub body: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "receivedVia")]
    pub received_via: ChannelIntegrationId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliverySchema {
    #[serde(rename = "channelIntegrationId")]
    pub channel_integration_id: ChannelIntegrationId,
    pub state: DeliveryStateSchema,
    #[serde(rename = "errorMessage", deserialize_with = "Option::deserialize")]
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageSchemaOutbound {
    pub id: MessageId,
    pub body: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "authorEmployeeId", deserialize_with = "Option::deserialize")]
    pub author_employee_id: Option<EmployeeId>,
    pub deliveries: Vec<DeliverySchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationResponse {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub messages: Vec<MessageSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateAttendanceLabelRequest {
    pub id: AttendanceLabelId,
    pub name: String,
    pub scope: AttendanceLabelScope,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewChannelConfigSmsAeroSms {
    pub email: String,
    #[serde(rename = "apiKey")]
    pub api_key: String,
    pub sign: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewChannelConfigSmscSms {
    pub login: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewChannelConfigTelegramBot {
    #[serde(rename = "botToken")]
    pub bot_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewChannelConfigTwilioSms {
    #[serde(rename = "accountSid")]
    pub account_sid: String,
    #[serde(rename = "authToken")]
    pub auth_token: String,
    pub from: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateChannelIntegrationRequest {
    pub id: ChannelIntegrationId,
    pub name: NonBlankName,
    pub config: NewChannelConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateClientRequest {
    pub id: ClientId,
    pub name: NonBlankName,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(default)]
    pub birthday: Option<LocalDate>,
    pub gender: Gender,
    #[serde(rename = "leadSourceId", default)]
    pub lead_source_id: Option<LeadSourceId>,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<CustomFieldValue>,
    #[serde(default)]
    pub contacts: Vec<ClientContactInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateDisciplineRequest {
    pub id: DisciplineId,
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateEmployeeRequest {
    pub id: EmployeeId,
    pub name: NonBlankName,
    #[serde(rename = "phoneNo", default)]
    pub phone_no: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(rename = "roleIds", default)]
    pub role_ids: Vec<RawUuid>,
    #[serde(rename = "grantedPermissions", default)]
    pub granted_permissions: Vec<UserPermission>,
    #[serde(rename = "revokedPermissions", default)]
    pub revoked_permissions: Vec<UserPermission>,
    #[serde(rename = "allBranchesAccess", default = "default_create_employee_request_all_branches_access")]
    pub all_branches_access: bool,
    #[serde(rename = "branchIds", default)]
    pub branch_ids: Vec<BranchId>,
}

fn default_create_employee_request_all_branches_access() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateHallRequest {
    pub id: HallId,
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateLeadSourceRequest {
    pub id: LeadSourceId,
    pub name: NonBlankName,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateRoleRequest {
    pub id: RawUuid,
    pub name: NonBlankName,
    pub permissions: Vec<UserPermission>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaymentInput {
    #[serde(default)]
    pub cash: Vec<CashPaymentInput>,
    #[serde(rename = "fromAdvance", default)]
    pub from_advance: Option<Money>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleItemInput {
    pub name: String,
    pub quantity: i32,
    #[serde(rename = "unitPrice")]
    pub unit_price: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateSaleRequest {
    pub id: SaleId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "soldOn")]
    pub sold_on: LocalDate,
    pub items: Vec<SaleItemInput>,
    #[serde(default)]
    pub payment: Option<PaymentInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateScheduleWidgetRequest {
    pub id: ScheduleWidgetId,
    pub name: NonBlankName,
    #[serde(default = "default_create_schedule_widget_request_enabled")]
    pub enabled: bool,
    #[serde(default = "default_create_schedule_widget_request_horizon")]
    pub horizon: WidgetHorizon,
    #[serde(rename = "showCoaches", default)]
    pub show_coaches: bool,
    #[serde(rename = "showHall", default = "default_create_schedule_widget_request_show_hall")]
    pub show_hall: bool,
    #[serde(rename = "showDisciplines", default = "default_create_schedule_widget_request_show_disciplines")]
    pub show_disciplines: bool,
    #[serde(rename = "excludedGroupIds", default)]
    pub excluded_group_ids: Vec<GroupId>,
}

fn default_create_schedule_widget_request_enabled() -> bool {
    true
}

fn default_create_schedule_widget_request_horizon() -> WidgetHorizon {
    match WidgetHorizon::try_from(30) {
        Ok(value) => value,
        Err(err) => panic!("invalid default 30: {err}"),
    }
}

fn default_create_schedule_widget_request_show_hall() -> bool {
    true
}

fn default_create_schedule_widget_request_show_disciplines() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateSessionRequest {
    pub id: SessionId,
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    #[serde(rename = "hallId")]
    pub hall_id: HallId,
    #[serde(rename = "employeeIds")]
    pub employee_ids: Vec<EmployeeId>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateTariffPlanRequest {
    pub id: TariffPlanId,
    pub name: NonBlankName,
    #[serde(deserialize_with = "Option::deserialize")]
    pub sessions: Option<PositiveInt>,
    #[serde(rename = "durationValue")]
    pub duration_value: PositiveInt,
    #[serde(rename = "durationUnit")]
    pub duration_unit: DurationUnit,
    pub price: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub id: TaskId,
    pub title: NonBlankName,
    pub description: String,
    #[serde(rename = "clientId", deserialize_with = "Option::deserialize")]
    pub client_id: Option<ClientId>,
    #[serde(rename = "dueDate", deserialize_with = "Option::deserialize")]
    pub due_date: Option<Instant>,
    #[serde(rename = "dueDateEnd", deserialize_with = "Option::deserialize")]
    pub due_date_end: Option<Instant>,
    #[serde(rename = "assigneeId", default)]
    pub assignee_id: Option<EmployeeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardWidgetBirthdays {
    pub id: DashboardWidgetId,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_dashboard_widget_birthdays_window")]
    pub window: BirthdayWindow,
    #[serde(default = "default_dashboard_widget_birthdays_limit")]
    pub limit: i32,
}

fn default_dashboard_widget_birthdays_window() -> BirthdayWindow {
    BirthdayWindow::Today
}

fn default_dashboard_widget_birthdays_limit() -> i32 {
    10
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardWidgetDebtors {
    pub id: DashboardWidgetId,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_dashboard_widget_debtors_limit")]
    pub limit: i32,
}

fn default_dashboard_widget_debtors_limit() -> i32 {
    10
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardWidgetSessions {
    pub id: DashboardWidgetId,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardWidgetUnclosedSessions {
    pub id: DashboardWidgetId,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_dashboard_widget_unclosed_sessions_limit")]
    pub limit: i32,
}

fn default_dashboard_widget_unclosed_sessions_limit() -> i32 {
    10
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DashboardSettings {
    #[serde(default)]
    pub widgets: Vec<DashboardWidget>,
    #[serde(default)]
    pub layout: Vec<DashboardWidgetId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebitFreezeSchema {
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DebitMembershipSchema {
    pub id: MembershipId,
    pub name: String,
    #[serde(rename = "sessionsRemaining", deserialize_with = "Option::deserialize")]
    pub sessions_remaining: Option<i32>,
    #[serde(rename = "sessionsTotal", deserialize_with = "Option::deserialize")]
    pub sessions_total: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteBranchRequest {
    pub ids: Vec<BranchId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteChannelIntegrationRequest {
    pub id: ChannelIntegrationId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteClientDocRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "docId")]
    pub doc_id: ClientDocId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteClientNoteRequest {
    #[serde(rename = "noteId")]
    pub note_id: ClientNoteId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteDisciplineRequest {
    pub ids: Vec<DisciplineId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteHallRequest {
    pub ids: Vec<HallId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeleteLeadSourceRequest {
    pub ids: Vec<LeadSourceId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetachTaskUploadRequest {
    #[serde(rename = "taskId")]
    pub task_id: TaskId,
    #[serde(rename = "uploadId")]
    pub upload_id: UploadId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisciplineDetailResponse {
    pub id: DisciplineId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisciplineListResponse {
    pub disciplines: Vec<DisciplineDetailResponse>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EmployeesDisplaySettings {
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub sort: Option<SortStateSchema>,
    #[serde(rename = "savedViews", default)]
    pub saved_views: Vec<SavedViewSchema>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupsDisplaySettings {
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub sort: Option<SortStateSchema>,
    #[serde(rename = "savedViews", default)]
    pub saved_views: Vec<SavedViewSchema>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TasksDisplaySettings {
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub sort: Option<SortStateSchema>,
    #[serde(rename = "savedViews", default)]
    pub saved_views: Vec<SavedViewSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplaySettings {
    #[serde(default)]
    pub clients: ClientsDisplaySettings,
    #[serde(default)]
    pub groups: GroupsDisplaySettings,
    #[serde(default)]
    pub employees: EmployeesDisplaySettings,
    #[serde(default)]
    pub tasks: TasksDisplaySettings,
    #[serde(default)]
    pub dashboard: DashboardSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditClientNoteRequest {
    #[serde(rename = "noteId")]
    pub note_id: ClientNoteId,
    pub text: ClientNoteText,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditClientRequest {
    pub id: ClientId,
    pub name: NonBlankName,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(default)]
    pub birthday: Option<LocalDate>,
    pub gender: Gender,
    #[serde(rename = "leadSourceId", default)]
    pub lead_source_id: Option<LeadSourceId>,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<CustomFieldValue>,
    #[serde(default)]
    pub contacts: Vec<ClientContactInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditGroupRequest {
    pub id: GroupId,
    pub name: NonBlankName,
    #[serde(rename = "disciplineIds", default)]
    pub discipline_ids: Vec<DisciplineId>,
    #[serde(rename = "employeeIds", default)]
    pub employee_ids: Vec<EmployeeId>,
    #[serde(rename = "shownInWidgets")]
    pub shown_in_widgets: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditScheduleWidgetRequest {
    pub id: ScheduleWidgetId,
    pub name: NonBlankName,
    pub enabled: bool,
    pub horizon: WidgetHorizon,
    #[serde(rename = "showCoaches")]
    pub show_coaches: bool,
    #[serde(rename = "showHall")]
    pub show_hall: bool,
    #[serde(rename = "showDisciplines")]
    pub show_disciplines: bool,
    #[serde(rename = "excludedGroupIds")]
    pub excluded_group_ids: Vec<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmployeeRole {
    pub id: RawUuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmployeeDetailResponse {
    pub id: EmployeeId,
    pub name: String,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(rename = "isOwner")]
    pub is_owner: bool,
    pub status: EmployeeAccessStatus,
    #[serde(rename = "lastSeenAt", default)]
    pub last_seen_at: Option<Instant>,
    #[serde(default)]
    pub online: bool,
    #[serde(rename = "joinedAt")]
    pub joined_at: Instant,
    pub roles: Vec<EmployeeRole>,
    #[serde(rename = "phoneNo", default)]
    pub phone_no: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(rename = "grantedPermissions", default)]
    pub granted_permissions: Vec<UserPermission>,
    #[serde(rename = "revokedPermissions", default)]
    pub revoked_permissions: Vec<UserPermission>,
    #[serde(rename = "allBranchesAccess", default = "default_employee_detail_response_all_branches_access")]
    pub all_branches_access: bool,
    #[serde(rename = "branchIds", default)]
    pub branch_ids: Vec<BranchId>,
}

fn default_employee_detail_response_all_branches_access() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmployeeListItem {
    pub id: EmployeeId,
    pub name: String,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(rename = "isOwner")]
    pub is_owner: bool,
    pub status: EmployeeAccessStatus,
    #[serde(rename = "lastSeenAt", default)]
    pub last_seen_at: Option<Instant>,
    #[serde(default)]
    pub online: bool,
    #[serde(rename = "joinedAt")]
    pub joined_at: Instant,
    pub roles: Vec<EmployeeRole>,
    #[serde(rename = "phoneNo", default)]
    pub phone_no: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmployeeListResponse {
    pub employees: Vec<EmployeeListItem>,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfirmMedicalCertificateRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "validUntil")]
    pub valid_until: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtendMembershipRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreezeMembershipRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupAttendanceRowSchema {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub name: String,
    #[serde(rename = "presentCount")]
    pub present_count: i32,
    #[serde(rename = "absentCount")]
    pub absent_count: i32,
    pub marks: Vec<AttendanceMarkSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupAttendanceResponse {
    pub sessions: Vec<AttendanceSessionSchema>,
    pub participants: Vec<GroupAttendanceRowSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupCreateRequest {
    pub id: GroupId,
    pub name: NonBlankName,
    #[serde(rename = "disciplineIds", default)]
    pub discipline_ids: Vec<DisciplineId>,
    #[serde(rename = "employeeIds", default)]
    pub employee_ids: Vec<EmployeeId>,
    #[serde(rename = "shownInWidgets", default = "default_group_create_request_shown_in_widgets")]
    pub shown_in_widgets: bool,
}

fn default_group_create_request_shown_in_widgets() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupDiscipline {
    pub id: DisciplineId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupEmployee {
    pub id: EmployeeId,
    pub name: String,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleSlot {
    #[serde(rename = "dayOfWeek")]
    pub day_of_week: DayOfWeek,
    #[serde(rename = "startAt")]
    pub start_at: LocalTime,
    #[serde(rename = "endAt")]
    pub end_at: LocalTime,
    #[serde(rename = "hallId")]
    pub hall_id: HallId,
    #[serde(rename = "hallName", default)]
    pub hall_name: Option<String>,
    #[serde(default)]
    pub validity: Option<Validity>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupDetailResponse {
    pub id: GroupId,
    pub name: String,
    pub schedule: Vec<ScheduleSlot>,
    #[serde(rename = "scheduleChangeAt", default)]
    pub schedule_change_at: Option<LocalDate>,
    #[serde(default)]
    pub disciplines: Vec<GroupDiscipline>,
    #[serde(default)]
    pub employees: Vec<GroupEmployee>,
    #[serde(rename = "shownInWidgets", default = "default_group_detail_response_shown_in_widgets")]
    pub shown_in_widgets: bool,
}

fn default_group_detail_response_shown_in_widgets() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupListItem {
    pub id: GroupId,
    pub name: String,
    pub schedule: Vec<ScheduleSlot>,
    #[serde(rename = "scheduleChangeAt", default)]
    pub schedule_change_at: Option<LocalDate>,
    pub employees: Vec<GroupEmployee>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupListRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "disciplineIds", default)]
    pub discipline_ids: Vec<DisciplineId>,
    #[serde(rename = "employeeIds", default)]
    pub employee_ids: Vec<EmployeeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupListResponse {
    pub groups: Vec<GroupListItem>,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupRosterMembership {
    pub id: MembershipId,
    pub name: String,
    pub activated: bool,
    #[serde(rename = "sessionsTotal", deserialize_with = "Option::deserialize")]
    pub sessions_total: Option<i32>,
    #[serde(rename = "sessionsRemaining", deserialize_with = "Option::deserialize")]
    pub sessions_remaining: Option<i32>,
    #[serde(rename = "endDate", deserialize_with = "Option::deserialize")]
    pub end_date: Option<LocalDate>,
    #[serde(rename = "endingSoon")]
    pub ending_soon: Vec<EndingSoonReason>,
    #[serde(rename = "closePending")]
    pub close_pending: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupRosterClient {
    pub id: ClientId,
    pub name: String,
    #[serde(rename = "avatarId", deserialize_with = "Option::deserialize")]
    pub avatar_id: Option<UploadId>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub membership: Option<GroupRosterMembership>,
    #[serde(rename = "hasNextMembership")]
    pub has_next_membership: bool,
    #[serde(rename = "unpaidSessions")]
    pub unpaid_sessions: i32,
    #[serde(rename = "canRepay")]
    pub can_repay: bool,
    pub balance: Money,
    #[serde(deserialize_with = "Option::deserialize")]
    pub attention: Option<GroupClientAttention>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupRosterResponse {
    pub clients: Vec<GroupRosterClient>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupSelectItem {
    pub id: GroupId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupSessionAttendanceSchema {
    pub present: i32,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleCoachSchema {
    pub id: EmployeeId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleHallSchema {
    pub id: HallId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupSessionSchema {
    pub id: SessionId,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    pub hall: ScheduleHallSchema,
    pub coaches: Vec<ScheduleCoachSchema>,
    #[serde(rename = "coachesOverridden")]
    pub coaches_overridden: bool,
    pub status: SessionStatus,
    #[serde(rename = "rescheduledFrom", deserialize_with = "Option::deserialize")]
    pub rescheduled_from: Option<LocalDate>,
    #[serde(rename = "isManual")]
    pub is_manual: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub attendance: Option<GroupSessionAttendanceSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupSessionsResponse {
    pub sessions: Vec<GroupSessionSchema>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub last: Option<GroupSessionSchema>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub next: Option<GroupSessionSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HallDetailResponse {
    pub id: HallId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HallListResponse {
    pub halls: Vec<HallDetailResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InboxCounterResponse {
    pub count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InboxItemSchemaClient {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "clientName")]
    pub client_name: String,
    #[serde(rename = "lastMessageBody")]
    pub last_message_body: String,
    #[serde(rename = "lastMessageAt")]
    pub last_message_at: String,
    #[serde(rename = "lastMessageDirection")]
    pub last_message_direction: InboxMessageDirectionSchema,
    #[serde(rename = "unreadCount")]
    pub unread_count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InboxItemSchemaUnresolved {
    #[serde(rename = "integrationId")]
    pub integration_id: ChannelIntegrationId,
    #[serde(rename = "channelName")]
    pub channel_name: String,
    pub address: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub username: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub phone: Option<String>,
    #[serde(rename = "unresolvedCount")]
    pub unresolved_count: i32,
    #[serde(rename = "lastMessageBody")]
    pub last_message_body: String,
    #[serde(rename = "lastMessageAt")]
    pub last_message_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InboxListResponse {
    pub items: Vec<InboxItemSchema>,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InitiatePaymentRequest {
    pub amount: i64,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssueMembershipRequest {
    pub id: MembershipId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "tariffPlanId", deserialize_with = "Option::deserialize")]
    pub tariff_plan_id: Option<TariffPlanId>,
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub sessions: Option<PositiveInt>,
    #[serde(rename = "groupIds")]
    pub group_ids: Vec<GroupId>,
    #[serde(rename = "durationValue")]
    pub duration_value: PositiveInt,
    #[serde(rename = "durationUnit")]
    pub duration_unit: DurationUnit,
    pub price: Money,
    #[serde(rename = "activationMode")]
    pub activation_mode: ActivationMode,
    #[serde(rename = "activateOn", default)]
    pub activate_on: Option<LocalDate>,
    #[serde(rename = "activationDeadline", default)]
    pub activation_deadline: Option<LocalDate>,
    #[serde(rename = "closeMode")]
    pub close_mode: CloseMode,
    #[serde(default)]
    pub payment: Option<PaymentInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JournalAbsenceNoticeSchema {
    pub phone: String,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JournalParticipantRequest {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JournalParticipantSchema {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub name: String,
    pub kind: ParticipationKind,
    #[serde(deserialize_with = "Option::deserialize")]
    pub presence: Option<AttendancePresence>,
    pub labels: Vec<AttendanceLabelSchema>,
    #[serde(rename = "absenceNotice", deserialize_with = "Option::deserialize")]
    pub absence_notice: Option<JournalAbsenceNoticeSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadSourceDetailResponse {
    pub id: LeadSourceId,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadSourceListResponse {
    #[serde(rename = "leadSources")]
    pub lead_sources: Vec<LeadSourceDetailResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    #[serde(rename = "branchId")]
    pub branch_id: BranchId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoginResponse {
    #[serde(rename = "accessToken")]
    pub access_token: String,
    #[serde(rename = "refreshToken")]
    pub refresh_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkAttendanceRequest {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(deserialize_with = "Option::deserialize")]
    pub presence: Option<AttendancePresence>,
    #[serde(rename = "labelIds", default)]
    pub label_ids: Vec<AttendanceLabelId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkConversationReadRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "upTo")]
    pub up_to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkNotificationsReadRequest {
    pub ids: Vec<RawUuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MedicalCertificateClientRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MedicalCertificateSettingsResponse {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkRemainingAbsentRequest {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "labelId")]
    pub label_id: AttendanceLabelId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaActivated {
    pub reason: ActivationReason,
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaCloseNotified {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaClosed {
    pub reason: CloseReason,
    #[serde(rename = "closedOn")]
    pub closed_on: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaDebitReversed {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "sessionDate")]
    pub session_date: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaDebited {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "sessionDate")]
    pub session_date: LocalDate,
    #[serde(rename = "debtRepayment")]
    pub debt_repayment: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaExtended {
    #[serde(rename = "previousEndDate")]
    pub previous_end_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaFrozen {
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
    #[serde(rename = "membershipEndDate")]
    pub membership_end_date: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaIssued {
    #[serde(rename = "activationMode")]
    pub activation_mode: ActivationMode,
    #[serde(rename = "activateOn", deserialize_with = "Option::deserialize")]
    pub activate_on: Option<LocalDate>,
    #[serde(rename = "activationDeadline", deserialize_with = "Option::deserialize")]
    pub activation_deadline: Option<LocalDate>,
    #[serde(rename = "closeMode")]
    pub close_mode: CloseMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaRevoked {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipEventSchemaUnfrozen {
    pub reason: UnfreezeReason,
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    #[serde(rename = "membershipEndDate")]
    pub membership_end_date: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipFreezeSchema {
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
    #[serde(rename = "frozenBy", deserialize_with = "Option::deserialize")]
    pub frozen_by: Option<EmployeeId>,
    pub status: FreezeStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipGroupSchema {
    pub id: GroupId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipHistoryBusinessProcess {
    #[serde(rename = "runId")]
    pub run_id: BusinessProcessRunId,
    #[serde(rename = "stepId")]
    pub step_id: BusinessProcessStepId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipHistoryEntrySchema {
    pub id: RawUuid,
    #[serde(rename = "occurredAt")]
    pub occurred_at: Instant,
    #[serde(rename = "actorId", deserialize_with = "Option::deserialize")]
    pub actor_id: Option<EmployeeId>,
    #[serde(rename = "actorName", deserialize_with = "Option::deserialize")]
    pub actor_name: Option<String>,
    pub event: MembershipEventSchema,
    /// Связанный запуск и шаг доступны сотруднику с правом управления бизнес-процессами.
    #[serde(rename = "businessProcess", deserialize_with = "Option::deserialize")]
    pub business_process: Option<MembershipHistoryBusinessProcess>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipHistoryRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipHistoryResponse {
    pub entries: Vec<MembershipHistoryEntrySchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipListRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipSaleSchema {
    #[serde(rename = "saleId")]
    pub sale_id: SaleId,
    pub paid: Money,
    pub debt: Money,
    #[serde(rename = "paymentState")]
    pub payment_state: SalePaymentState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipStateSchemaActive {
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    #[serde(rename = "termPosition")]
    pub term_position: TermPosition,
    #[serde(rename = "endingSoon")]
    pub ending_soon: Vec<EndingSoonReason>,
    #[serde(rename = "closePending")]
    pub close_pending: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub freeze: Option<MembershipFreezeSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipStateSchemaClosed {
    #[serde(rename = "startDate")]
    pub start_date: LocalDate,
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    #[serde(rename = "closedOn")]
    pub closed_on: LocalDate,
    pub reason: CloseReason,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipStateSchemaInactive {
    #[serde(rename = "activateOn", deserialize_with = "Option::deserialize")]
    pub activate_on: Option<LocalDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipStateSchemaRevoked {
    #[serde(rename = "startDate", deserialize_with = "Option::deserialize")]
    pub start_date: Option<LocalDate>,
    #[serde(rename = "endDate", deserialize_with = "Option::deserialize")]
    pub end_date: Option<LocalDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipSchema {
    pub id: MembershipId,
    pub name: String,
    #[serde(rename = "tariffPlanId", deserialize_with = "Option::deserialize")]
    pub tariff_plan_id: Option<TariffPlanId>,
    #[serde(rename = "sessionsTotal", deserialize_with = "Option::deserialize")]
    pub sessions_total: Option<i32>,
    #[serde(rename = "sessionsRemaining", deserialize_with = "Option::deserialize")]
    pub sessions_remaining: Option<i32>,
    #[serde(rename = "durationValue")]
    pub duration_value: i32,
    #[serde(rename = "durationUnit")]
    pub duration_unit: DurationUnit,
    pub price: Money,
    #[serde(rename = "activationMode")]
    pub activation_mode: ActivationMode,
    #[serde(rename = "activationDeadline", deserialize_with = "Option::deserialize")]
    pub activation_deadline: Option<LocalDate>,
    #[serde(rename = "closeMode")]
    pub close_mode: CloseMode,
    #[serde(rename = "issuedOn")]
    pub issued_on: LocalDate,
    pub groups: Vec<MembershipGroupSchema>,
    pub state: MembershipStateSchema,
    pub sale: MembershipSaleSchema,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MembershipListResponse {
    pub memberships: Vec<MembershipSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationSubjectSchemaClient {
    pub id: ClientId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationSubjectSchemaGroup {
    pub id: GroupId,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessComparisonValueBoolean as "BusinessProcessComparisonValueBoolean" {
        pub value: bool,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessComparisonValueNumber as "BusinessProcessComparisonValueNumber" {
        pub value: u32,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessComparisonValueMembershipState as "BusinessProcessComparisonValueMembershipState" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub value: BusinessProcessMembershipState,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessComparisonValueTermPosition as "BusinessProcessComparisonValueTermPosition" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub value: TermPosition,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessComparisonValueFreezeState as "BusinessProcessComparisonValueFreezeState" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub value: BusinessProcessFreezeState,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessTextFragmentText as "BusinessProcessTextFragmentText" {
        pub text: String,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessTextFragmentField as "BusinessProcessTextFragmentField" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub field: BusinessProcessTextField,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftComparison as "BusinessProcessDraftComparison" {
        #[serde(default, deserialize_with = "crate::support::deserialize_optional_string_enum")]
        pub field: Option<BusinessProcessComparisonField>,
        #[serde(default, deserialize_with = "crate::support::deserialize_optional_string_enum")]
        pub operator: Option<BusinessProcessComparisonOperator>,
        #[serde(default)]
        pub value: Option<BusinessProcessComparisonValue>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftConditionAll as "BusinessProcessDraftConditionAll" {
        pub conditions: Vec<BusinessProcessDraftCondition>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftConditionAny as "BusinessProcessDraftConditionAny" {
        pub conditions: Vec<BusinessProcessDraftCondition>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftConditionCompare as "BusinessProcessDraftConditionCompare" {
        pub comparison: BusinessProcessDraftComparison,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftTaskAssigneeUnassigned as "BusinessProcessDraftTaskAssigneeUnassigned" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftTaskAssigneeEmployee as "BusinessProcessDraftTaskAssigneeEmployee" {
        #[serde(rename = "employeeId", default)]
        pub employee_id: Option<EmployeeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftTaskAssigneeIssuer as "BusinessProcessDraftTaskAssigneeIssuer" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNotificationRecipientEmployee as "BusinessProcessDraftNotificationRecipientEmployee" {
        #[serde(rename = "employeeId", default)]
        pub employee_id: Option<EmployeeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNotificationRecipientIssuer as "BusinessProcessDraftNotificationRecipientIssuer" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftEmailRecipientClientPrimaryEmail as "BusinessProcessDraftEmailRecipientClientPrimaryEmail" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftEmailRecipientEmployee as "BusinessProcessDraftEmailRecipientEmployee" {
        #[serde(rename = "employeeId", default)]
        pub employee_id: Option<EmployeeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftEmailRecipientIssuer as "BusinessProcessDraftEmailRecipientIssuer" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeStart as "BusinessProcessDraftNodeStart" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub next: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeCondition as "BusinessProcessDraftNodeCondition" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub condition: Option<BusinessProcessDraftCondition>,
        #[serde(rename = "onTrue", default)]
        pub on_true: Option<BusinessProcessNodeId>,
        #[serde(rename = "onFalse", default)]
        pub on_false: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeMembershipClose as "BusinessProcessDraftNodeMembershipClose" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub next: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeMembershipExtend as "BusinessProcessDraftNodeMembershipExtend" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub days: Option<PositiveInt>,
        #[serde(default)]
        pub reason: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(default)]
        pub next: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeTaskCreate as "BusinessProcessDraftNodeTaskCreate" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub title: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(default)]
        pub description: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(rename = "dueInDays", default)]
        pub due_in_days: Option<u32>,
        #[serde(default)]
        pub assignee: Option<BusinessProcessDraftTaskAssignee>,
        #[serde(default)]
        pub next: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeNotificationSend as "BusinessProcessDraftNodeNotificationSend" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub recipient: Option<BusinessProcessDraftNotificationRecipient>,
        #[serde(default)]
        pub title: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(default)]
        pub text: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(default)]
        pub next: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeEmailSend as "BusinessProcessDraftNodeEmailSend" {
        pub id: BusinessProcessNodeId,
        #[serde(default)]
        pub recipient: Option<BusinessProcessDraftEmailRecipient>,
        #[serde(default)]
        pub subject: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(default)]
        pub text: Option<Vec<BusinessProcessTextFragment>>,
        #[serde(default)]
        pub next: Option<BusinessProcessNodeId>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftNodeEnd as "BusinessProcessDraftNodeEnd" {
        pub id: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    /// Редактируемое определение процесса.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDraftDefinition as "BusinessProcessDraftDefinition" {
        #[serde(rename = "schemaVersion", deserialize_with = "crate::support::deserialize_literal_i32::<_, 1>")]
        pub schema_version: i32,
        #[serde(rename = "eventType", deserialize_with = "crate::support::deserialize_string_enum")]
        pub event_type: BusinessProcessEventType,
        #[serde(rename = "startNodeId", default)]
        pub start_node_id: Option<BusinessProcessNodeId>,
        pub nodes: Vec<BusinessProcessDraftNode>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedComparison as "BusinessProcessPublishedComparison" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub field: BusinessProcessComparisonField,
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub operator: BusinessProcessComparisonOperator,
        pub value: BusinessProcessComparisonValue,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedConditionAll as "BusinessProcessPublishedConditionAll" {
        pub conditions: Vec<BusinessProcessPublishedCondition>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedConditionAny as "BusinessProcessPublishedConditionAny" {
        pub conditions: Vec<BusinessProcessPublishedCondition>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedConditionCompare as "BusinessProcessPublishedConditionCompare" {
        pub comparison: BusinessProcessPublishedComparison,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedTaskAssigneeUnassigned as "BusinessProcessPublishedTaskAssigneeUnassigned" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedTaskAssigneeEmployee as "BusinessProcessPublishedTaskAssigneeEmployee" {
        #[serde(rename = "employeeId")]
        pub employee_id: EmployeeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedTaskAssigneeIssuer as "BusinessProcessPublishedTaskAssigneeIssuer" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNotificationRecipientEmployee as "BusinessProcessPublishedNotificationRecipientEmployee" {
        #[serde(rename = "employeeId")]
        pub employee_id: EmployeeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNotificationRecipientIssuer as "BusinessProcessPublishedNotificationRecipientIssuer" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedEmailRecipientClientPrimaryEmail as "BusinessProcessPublishedEmailRecipientClientPrimaryEmail" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedEmailRecipientEmployee as "BusinessProcessPublishedEmailRecipientEmployee" {
        #[serde(rename = "employeeId")]
        pub employee_id: EmployeeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedEmailRecipientIssuer as "BusinessProcessPublishedEmailRecipientIssuer" {}
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeStart as "BusinessProcessPublishedNodeStart" {
        pub id: BusinessProcessNodeId,
        pub next: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeCondition as "BusinessProcessPublishedNodeCondition" {
        pub id: BusinessProcessNodeId,
        pub condition: BusinessProcessPublishedCondition,
        #[serde(rename = "onTrue")]
        pub on_true: BusinessProcessNodeId,
        #[serde(rename = "onFalse")]
        pub on_false: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeMembershipClose as "BusinessProcessPublishedNodeMembershipClose" {
        pub id: BusinessProcessNodeId,
        pub next: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeMembershipExtend as "BusinessProcessPublishedNodeMembershipExtend" {
        pub id: BusinessProcessNodeId,
        pub days: PositiveInt,
        pub reason: Vec<BusinessProcessTextFragment>,
        pub next: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeTaskCreate as "BusinessProcessPublishedNodeTaskCreate" {
        pub id: BusinessProcessNodeId,
        pub title: Vec<BusinessProcessTextFragment>,
        pub description: Vec<BusinessProcessTextFragment>,
        #[serde(rename = "dueInDays", deserialize_with = "Option::deserialize")]
        pub due_in_days: Option<u32>,
        pub assignee: BusinessProcessPublishedTaskAssignee,
        pub next: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeNotificationSend as "BusinessProcessPublishedNodeNotificationSend" {
        pub id: BusinessProcessNodeId,
        pub recipient: BusinessProcessPublishedNotificationRecipient,
        pub title: Vec<BusinessProcessTextFragment>,
        pub text: Vec<BusinessProcessTextFragment>,
        pub next: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeEmailSend as "BusinessProcessPublishedNodeEmailSend" {
        pub id: BusinessProcessNodeId,
        pub recipient: BusinessProcessPublishedEmailRecipient,
        pub subject: Vec<BusinessProcessTextFragment>,
        pub text: Vec<BusinessProcessTextFragment>,
        pub next: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedNodeEnd as "BusinessProcessPublishedNodeEnd" {
        pub id: BusinessProcessNodeId,
    }
}

crate::support::json_object! {
    /// Неизменяемое определение опубликованной версии.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishedDefinition as "BusinessProcessPublishedDefinition" {
        #[serde(rename = "schemaVersion", deserialize_with = "crate::support::deserialize_literal_i32::<_, 1>")]
        pub schema_version: i32,
        #[serde(rename = "eventType", deserialize_with = "crate::support::deserialize_string_enum")]
        pub event_type: BusinessProcessEventType,
        #[serde(rename = "startNodeId")]
        pub start_node_id: BusinessProcessNodeId,
        pub nodes: Vec<BusinessProcessPublishedNode>,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPosition as "BusinessProcessPosition" {
        pub x: f64,
        pub y: f64,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessViewport as "BusinessProcessViewport" {
        pub x: f64,
        pub y: f64,
        pub zoom: f64,
    }
}

crate::support::json_object! {
    /// Координаты по идентификатору узла и сохранённое положение камеры.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessLayout as "BusinessProcessLayout" {
        pub positions: IndexMap<BusinessProcessNodeId, BusinessProcessPosition>,
        #[serde(default)]
        pub viewport: Option<BusinessProcessViewport>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessDraft {
    pub id: BusinessProcessId,
    pub name: String,
    #[serde(rename = "draftRevision")]
    pub draft_revision: i64,
    pub definition: BusinessProcessDraftDefinition,
    pub layout: BusinessProcessLayout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessVersionSummary {
    pub id: BusinessProcessVersionId,
    #[serde(rename = "versionNumber")]
    pub version_number: i32,
    #[serde(rename = "publishedAt")]
    pub published_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPublishedVersion {
    pub id: BusinessProcessVersionId,
    #[serde(rename = "versionNumber")]
    pub version_number: i32,
    #[serde(rename = "publishedAt")]
    pub published_at: Instant,
    pub definition: BusinessProcessPublishedDefinition,
    pub layout: BusinessProcessLayout,
}

/// Активная версия для события. Может принадлежать соседнему процессу того же события.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessActiveVersion {
    pub id: BusinessProcessVersionId,
    #[serde(rename = "versionNumber")]
    pub version_number: i32,
    #[serde(rename = "publishedAt")]
    pub published_at: Instant,
    #[serde(rename = "processId")]
    pub process_id: BusinessProcessId,
    #[serde(rename = "processName")]
    pub process_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessListItem {
    pub id: BusinessProcessId,
    pub name: String,
    #[serde(rename = "eventType")]
    pub event_type: BusinessProcessEventType,
    #[serde(rename = "latestVersion", deserialize_with = "Option::deserialize")]
    pub latest_version: Option<BusinessProcessVersionSummary>,
    #[serde(rename = "isActive")]
    pub is_active: bool,
    #[serde(rename = "hasUnpublishedChanges")]
    pub has_unpublished_changes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessListResponse {
    pub items: Vec<BusinessProcessListItem>,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessDetailResponse {
    pub draft: BusinessProcessDraft,
    #[serde(rename = "latestVersion", deserialize_with = "Option::deserialize")]
    pub latest_version: Option<BusinessProcessPublishedVersion>,
    #[serde(rename = "hasUnpublishedChanges")]
    pub has_unpublished_changes: bool,
    #[serde(rename = "bindingRevision")]
    pub binding_revision: i64,
    #[serde(rename = "activeVersion", deserialize_with = "Option::deserialize")]
    pub active_version: Option<BusinessProcessActiveVersion>,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessCreateRequest as "BusinessProcessCreateRequest" {
        pub name: NonBlankName,
        #[serde(rename = "eventType", deserialize_with = "crate::support::deserialize_string_enum")]
        pub event_type: BusinessProcessEventType,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessSaveDraftRequest as "BusinessProcessSaveDraftRequest" {
        pub id: BusinessProcessId,
        pub name: NonBlankName,
        #[serde(rename = "expectedDraftRevision")]
        pub expected_draft_revision: i64,
        pub definition: BusinessProcessDraftDefinition,
        pub layout: BusinessProcessLayout,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPublishRequest as "BusinessProcessPublishRequest" {
        pub id: BusinessProcessId,
        #[serde(rename = "expectedDraftRevision")]
        pub expected_draft_revision: i64,
        #[serde(rename = "expectedBindingRevision")]
        pub expected_binding_revision: i64,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPublishResponse {
    #[serde(rename = "versionId")]
    pub version_id: BusinessProcessVersionId,
    #[serde(rename = "versionNumber")]
    pub version_number: i32,
    #[serde(rename = "draftRevision")]
    pub draft_revision: i64,
    #[serde(rename = "bindingRevision")]
    pub binding_revision: i64,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessDisableRequest as "BusinessProcessDisableRequest" {
        pub id: BusinessProcessId,
        #[serde(rename = "expectedBindingRevision")]
        pub expected_binding_revision: i64,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessDisableResponse {
    #[serde(rename = "bindingRevision")]
    pub binding_revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessTemplate {
    pub key: String,
    pub revision: i32,
    pub name: String,
    pub description: String,
    #[serde(rename = "eventType")]
    pub event_type: BusinessProcessEventType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessCatalogResponse {
    pub templates: Vec<BusinessProcessTemplate>,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessInstallTemplateRequest as "BusinessProcessInstallTemplateRequest" {
        #[serde(rename = "templateKey")]
        pub template_key: String,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessComparisonFieldCapability {
    pub field: BusinessProcessComparisonField,
    #[serde(rename = "valueType")]
    pub value_type: BusinessProcessComparisonValueType,
    pub operators: Vec<BusinessProcessComparisonOperator>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessEventCapabilities {
    #[serde(rename = "eventType")]
    pub event_type: BusinessProcessEventType,
    #[serde(rename = "nodeTypes")]
    pub node_types: Vec<BusinessProcessNodeType>,
    #[serde(rename = "comparisonFields")]
    pub comparison_fields: Vec<BusinessProcessComparisonFieldCapability>,
    #[serde(rename = "textFields")]
    pub text_fields: Vec<BusinessProcessTextField>,
    #[serde(rename = "taskAssignees")]
    pub task_assignees: Vec<BusinessProcessTaskAssigneeType>,
    #[serde(rename = "notificationRecipients")]
    pub notification_recipients: Vec<BusinessProcessNotificationRecipientType>,
    #[serde(rename = "emailRecipients")]
    pub email_recipients: Vec<BusinessProcessEmailRecipientType>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessEditorCapabilitiesResponse {
    pub events: Vec<BusinessProcessEventType>,
    #[serde(rename = "selectedEvent", deserialize_with = "Option::deserialize")]
    pub selected_event: Option<BusinessProcessEventCapabilities>,
}

/// Проверка текущей схемы, включая несохранённые настройки.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessValidateRequest {
    pub definition: BusinessProcessDraftDefinition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessIssueField {
    #[serde(rename = "nodeId")]
    pub node_id: BusinessProcessNodeId,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessIssueOutput {
    #[serde(rename = "nodeId")]
    pub node_id: BusinessProcessNodeId,
    pub output: BusinessProcessOutput,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessIssueNode {
    #[serde(rename = "nodeId")]
    pub node_id: BusinessProcessNodeId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessIssueStart {
    #[serde(rename = "nodeId", deserialize_with = "Option::deserialize")]
    pub node_id: Option<BusinessProcessNodeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessIssuePalette {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessIssue {
    pub code: String,
    pub scope: BusinessProcessIssueScope,
    pub target: BusinessProcessIssueTarget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessValidationResponse {
    pub issues: Vec<BusinessProcessIssue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessErrorResponse {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub fields: Option<Vec<FieldError>>,
    #[serde(default)]
    pub issues: Option<Vec<BusinessProcessIssue>>,
}

crate::support::json_object! {
    /// Предпросмотр текущей схемы редактора на абонементе организации.
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessPreviewRequest as "BusinessProcessPreviewRequest" {
        pub definition: BusinessProcessDraftDefinition,
        #[serde(rename = "membershipId")]
        pub membership_id: MembershipId,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeStart {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewComparison {
    pub path: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub actual: Option<BusinessProcessComparisonValue>,
    pub matched: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeCondition {
    pub matched: bool,
    #[serde(default)]
    pub comparisons: Vec<BusinessProcessPreviewComparison>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeMembershipClose {
    #[serde(rename = "closedOn")]
    pub closed_on: LocalDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeMembershipExtend {
    #[serde(rename = "endDate")]
    pub end_date: LocalDate,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeTaskCreate {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub title: String,
    pub description: String,
    #[serde(rename = "dueDate", deserialize_with = "Option::deserialize")]
    pub due_date: Option<Instant>,
    #[serde(rename = "assigneeId", deserialize_with = "Option::deserialize")]
    pub assignee_id: Option<EmployeeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeNotificationSend {
    #[serde(rename = "employeeId")]
    pub employee_id: EmployeeId,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeEmailSend {
    pub to: Vec<String>,
    pub subject: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewOutcomeEnd {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewStep {
    #[serde(rename = "nodeId")]
    pub node_id: BusinessProcessNodeId,
    pub outcome: BusinessProcessPreviewOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessPreviewResponse {
    pub steps: Vec<BusinessProcessPreviewStep>,
}

/// Абонемент и клиент, связанные с исходным событием.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessRunSource {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
    #[serde(rename = "membershipName")]
    pub membership_name: String,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "clientName")]
    pub client_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessRunListItem {
    pub id: BusinessProcessRunId,
    #[serde(rename = "processId")]
    pub process_id: BusinessProcessId,
    #[serde(rename = "processName")]
    pub process_name: String,
    #[serde(rename = "eventType")]
    pub event_type: BusinessProcessEventType,
    pub version: BusinessProcessVersionSummary,
    #[serde(deserialize_with = "Option::deserialize")]
    pub source: Option<BusinessProcessRunSource>,
    pub state: BusinessProcessRunState,
    /// Статус письма текущего шага, пока запуск ожидает отправки или обработки её исхода.
    #[serde(rename = "waitingEmailStatus", deserialize_with = "Option::deserialize")]
    pub waiting_email_status: Option<BusinessProcessEmailStatus>,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    #[serde(rename = "startedAt", deserialize_with = "Option::deserialize")]
    pub started_at: Option<Instant>,
    #[serde(rename = "finishedAt", deserialize_with = "Option::deserialize")]
    pub finished_at: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessRunListResponse {
    pub items: Vec<BusinessProcessRunListItem>,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessAttemptError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessStepAttempt {
    #[serde(rename = "attemptNumber")]
    pub attempt_number: i32,
    #[serde(rename = "startedAt")]
    pub started_at: Instant,
    #[serde(rename = "finishedAt", deserialize_with = "Option::deserialize")]
    pub finished_at: Option<Instant>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub outcome: Option<String>,
    /// Разрешённые параметры конкретной попытки.
    #[serde(rename = "inputValues", deserialize_with = "Option::deserialize")]
    pub input_values: Option<IndexMap<String, Value>>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub error: Option<BusinessProcessAttemptError>,
}

/// Результат шлюза или ссылки и изменения, зафиксированные предметным шагом.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessStepResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub matched: Option<bool>,
    #[serde(rename = "nextNodeId", deserialize_with = "Option::deserialize")]
    pub next_node_id: Option<BusinessProcessNodeId>,
    #[serde(rename = "membershipId", deserialize_with = "Option::deserialize")]
    pub membership_id: Option<MembershipId>,
    #[serde(rename = "endDate", deserialize_with = "Option::deserialize")]
    pub end_date: Option<LocalDate>,
    #[serde(rename = "taskId", deserialize_with = "Option::deserialize")]
    pub task_id: Option<TaskId>,
    #[serde(rename = "notificationId", deserialize_with = "Option::deserialize")]
    pub notification_id: Option<NotificationId>,
}

/// SENT означает подтверждённый приём сообщения сервером SMTP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessStepEmail {
    pub id: OrgEmailId,
    pub status: BusinessProcessEmailStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessStep {
    pub id: BusinessProcessStepId,
    #[serde(rename = "nodeId")]
    pub node_id: BusinessProcessNodeId,
    pub state: BusinessProcessStepState,
    #[serde(rename = "startedAt")]
    pub started_at: Instant,
    #[serde(rename = "finishedAt", deserialize_with = "Option::deserialize")]
    pub finished_at: Option<Instant>,
    #[serde(rename = "lastFailureId", deserialize_with = "Option::deserialize")]
    pub last_failure_id: Option<BusinessProcessFailureId>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub result: Option<BusinessProcessStepResult>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub email: Option<BusinessProcessStepEmail>,
    pub attempts: Vec<BusinessProcessStepAttempt>,
}

/// Снимок версии запуска. При неподдерживаемой схеме оба поля графа равны null.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessRunVersion {
    pub id: BusinessProcessVersionId,
    #[serde(rename = "versionNumber")]
    pub version_number: i32,
    #[serde(rename = "publishedAt")]
    pub published_at: Instant,
    #[serde(deserialize_with = "Option::deserialize")]
    pub definition: Option<BusinessProcessPublishedDefinition>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub layout: Option<BusinessProcessLayout>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BusinessProcessRunDetailResponse {
    pub run: BusinessProcessRunListItem,
    pub version: BusinessProcessRunVersion,
    #[serde(rename = "currentNodeId", deserialize_with = "Option::deserialize")]
    pub current_node_id: Option<BusinessProcessNodeId>,
    #[serde(rename = "nextAttemptAt", deserialize_with = "Option::deserialize")]
    pub next_attempt_at: Option<Instant>,
    pub steps: Vec<BusinessProcessStep>,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct BusinessProcessRetryRequest as "BusinessProcessRetryRequest" {
        #[serde(rename = "runId")]
        pub run_id: BusinessProcessRunId,
        #[serde(rename = "lastFailureId")]
        pub last_failure_id: BusinessProcessFailureId,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationSubjectSchemaBusinessProcessRun {
    pub id: BusinessProcessRunId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationSubjectSchemaNone {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: RawUuid,
    pub title: String,
    pub body: String,
    pub subject: NotificationSubjectSchema,
    #[serde(rename = "isRead")]
    pub is_read: bool,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationsResponse {
    pub notifications: Vec<NotificationItem>,
    #[serde(rename = "unreadCount")]
    pub unread_count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrgBalanceJournalEntry {
    pub id: RawUuid,
    pub amount: Money,
    #[serde(rename = "balanceAfter")]
    pub balance_after: Money,
    #[serde(rename = "operationType")]
    pub operation_type: OrgBalanceOperationType,
    pub description: String,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrgBalanceDetailResponse {
    #[serde(rename = "totalAmount")]
    pub total_amount: Money,
    pub history: Vec<OrgBalanceJournalEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrgSettingsResponse {
    pub name: String,
    pub timezone: String,
    pub currency: Currency,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticipantDebitStateSchemaDebited {
    pub membership: DebitMembershipSchema,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticipantDebitStateSchemaNoMembership {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticipantDebitStateSchemaNotDebited {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticipantDebitStateSchemaWillDebit {
    pub membership: DebitMembershipSchema,
    pub activates: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub freeze: Option<DebitFreezeSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticipantDebitSchema {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    pub debit: ParticipantDebitStateSchema,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaySaleRequest {
    #[serde(rename = "saleId")]
    pub sale_id: SaleId,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    pub payment: PaymentInput,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaymentUrlResponse {
    #[serde(rename = "paymentId")]
    pub payment_id: RawUuid,
    #[serde(rename = "confirmationUrl")]
    pub confirmation_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PayoutAdvanceRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "cashAccountId")]
    pub cash_account_id: CashAccountId,
    pub amount: Money,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicScheduleSessionSchema {
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    #[serde(rename = "groupName")]
    pub group_name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub hall: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub disciplines: Option<Vec<String>>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub coaches: Option<Vec<String>>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicScheduleResponse {
    pub today: LocalDate,
    #[serde(rename = "periodStart")]
    pub period_start: LocalDate,
    #[serde(rename = "periodEnd")]
    pub period_end: LocalDate,
    pub sessions: Vec<PublicScheduleSessionSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenameClientDocRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "docId")]
    pub doc_id: ClientDocId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoveClientFromGroupRequest {
    #[serde(rename = "clientIds")]
    pub client_ids: Vec<ClientId>,
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RepayDebtRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
    #[serde(rename = "sessionIds")]
    pub session_ids: Vec<SessionId>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReportFilter {
    #[serde(default)]
    pub from: Option<LocalDate>,
    #[serde(default)]
    pub to: Option<LocalDate>,
    #[serde(rename = "branchId", default)]
    pub branch_id: Option<BranchId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportValueAmount {
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportValueCount {
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportValuePercent {
    pub share: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportsTableExportRequest {
    #[serde(default)]
    pub filter: ReportFilter,
    #[serde(default = "default_reports_table_export_request_format")]
    pub format: ExportFormat,
}

fn default_reports_table_export_request_format() -> ExportFormat {
    ExportFormat::Csv
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportsTableRow {
    #[serde(rename = "reportId")]
    pub report_id: String,
    pub label: String,
    pub value: ReportValue,
    #[serde(deserialize_with = "Option::deserialize")]
    pub base: Option<ReportValue>,
    pub better: ReportBetter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportsTableResponse {
    pub period: DateRange,
    #[serde(rename = "basePeriod")]
    pub base_period: DateRange,
    pub rows: Vec<ReportsTableRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RescheduleSessionRequest {
    #[serde(rename = "newDate")]
    pub new_date: LocalDate,
    #[serde(rename = "newStartTime")]
    pub new_start_time: LocalTime,
    #[serde(rename = "newEndTime")]
    pub new_end_time: LocalTime,
    #[serde(rename = "newHallId")]
    pub new_hall_id: HallId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResendEmailConfirmationResponse {
    pub status: ResendEmailStatus,
    #[serde(rename = "retryAfterSeconds")]
    pub retry_after_seconds: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResetPasswordRequest {
    pub token: String,
    #[serde(rename = "newPassword")]
    pub new_password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RestoreClientRequest {
    #[serde(rename = "clientIds")]
    pub client_ids: Vec<ClientId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReturnSaleRequest {
    #[serde(rename = "saleId")]
    pub sale_id: SaleId,
    pub amount: Money,
    pub reason: String,
    #[serde(rename = "cashAccountId", default)]
    pub cash_account_id: Option<CashAccountId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReverseTransactionRequest {
    #[serde(rename = "transactionId")]
    pub transaction_id: LedgerTransactionId,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevokeMembershipRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleItem {
    pub id: RawUuid,
    pub name: String,
    pub permissions: Vec<UserPermission>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleListResponse {
    pub roles: Vec<RoleItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleCashPartSchema {
    #[serde(rename = "cashAccountId")]
    pub cash_account_id: CashAccountId,
    #[serde(rename = "cashAccountName")]
    pub cash_account_name: String,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleItemSchema {
    pub id: SaleItemId,
    pub kind: SaleItemKind,
    pub name: String,
    pub quantity: i32,
    #[serde(rename = "unitPrice")]
    pub unit_price: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleOperationSchema {
    pub id: LedgerTransactionId,
    pub kind: LedgerKind,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    pub amount: Money,
    pub cash: Vec<SaleCashPartSchema>,
    #[serde(rename = "fromAdvance")]
    pub from_advance: Money,
    #[serde(rename = "performedBy", deserialize_with = "Option::deserialize")]
    pub performed_by: Option<PerformedBy>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub comment: Option<String>,
    pub reversed: bool,
    #[serde(rename = "canReverse")]
    pub can_reverse: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleDetailResponse {
    pub id: SaleId,
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "soldOn")]
    pub sold_on: LocalDate,
    #[serde(rename = "performedBy", deserialize_with = "Option::deserialize")]
    pub performed_by: Option<PerformedBy>,
    pub items: Vec<SaleItemSchema>,
    pub total: Money,
    pub paid: Money,
    pub returned: Money,
    pub debt: Money,
    #[serde(rename = "paymentState")]
    pub payment_state: SalePaymentState,
    #[serde(rename = "cancelledAt", deserialize_with = "Option::deserialize")]
    pub cancelled_at: Option<Instant>,
    #[serde(rename = "cancelReason", deserialize_with = "Option::deserialize")]
    pub cancel_reason: Option<String>,
    pub operations: Vec<SaleOperationSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleRequest {
    #[serde(rename = "saleId")]
    pub sale_id: SaleId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveCashAccountRequest {
    pub id: CashAccountId,
    pub name: String,
    pub kind: CashAccountKind,
    #[serde(rename = "branchId", default)]
    pub branch_id: Option<BranchId>,
    #[serde(rename = "openingBalance", default)]
    pub opening_balance: Option<Money>,
    #[serde(rename = "openingOn", default)]
    pub opening_on: Option<LocalDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveCashArticleRequest {
    pub id: CashArticleId,
    pub name: String,
    pub direction: CashDirection,
    #[serde(rename = "parentId", default)]
    pub parent_id: Option<CashArticleId>,
    #[serde(rename = "isGroup", default)]
    pub is_group: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveCustomFieldsRequest {
    #[serde(rename = "entityType")]
    pub entity_type: String,
    pub fields: Vec<CustomFieldDefinition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleDisciplineSchema {
    pub id: DisciplineId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleListRequest {
    pub from: LocalDate,
    pub to: LocalDate,
    #[serde(rename = "disciplineIds", default)]
    pub discipline_ids: Vec<DisciplineId>,
    #[serde(rename = "hallIds", default)]
    pub hall_ids: Vec<HallId>,
    #[serde(rename = "employeeIds", default)]
    pub employee_ids: Vec<EmployeeId>,
    #[serde(rename = "groupIds", default)]
    pub group_ids: Vec<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleSessionSchema {
    pub id: SessionId,
    pub group: ScheduleGroupSchema,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    pub hall: ScheduleHallSchema,
    pub coaches: Vec<ScheduleCoachSchema>,
    pub disciplines: Vec<ScheduleDisciplineSchema>,
    pub status: SessionStatus,
    #[serde(rename = "colorKey")]
    pub color_key: SessionColorKey,
    #[serde(rename = "coachesOverridden")]
    pub coaches_overridden: bool,
    #[serde(rename = "rescheduledFrom", deserialize_with = "Option::deserialize")]
    pub rescheduled_from: Option<LocalDate>,
    #[serde(rename = "isManual")]
    pub is_manual: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleListResponse {
    pub sessions: Vec<ScheduleSessionSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleWidgetDetailResponse {
    pub id: ScheduleWidgetId,
    pub name: String,
    #[serde(rename = "publicKey")]
    pub public_key: String,
    pub enabled: bool,
    pub horizon: WidgetHorizon,
    #[serde(rename = "showCoaches")]
    pub show_coaches: bool,
    #[serde(rename = "showHall")]
    pub show_hall: bool,
    #[serde(rename = "showDisciplines")]
    pub show_disciplines: bool,
    #[serde(rename = "excludedGroupIds")]
    pub excluded_group_ids: Vec<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleWidgetIdRequest {
    pub id: ScheduleWidgetId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleWidgetListItem {
    pub id: ScheduleWidgetId,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleWidgetListResponse {
    pub widgets: Vec<ScheduleWidgetListItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SendEmployeeAccessRequest {
    #[serde(rename = "employeeId")]
    pub employee_id: EmployeeId,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SendMessageRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "channelIntegrationId")]
    pub channel_integration_id: ChannelIntegrationId,
    pub body: String,
    #[serde(rename = "contactId", default)]
    pub contact_id: Option<ClientContactId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDebitPreviewResponse {
    pub participants: Vec<ParticipantDebitSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDetailResponse {
    pub id: SessionId,
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
    #[serde(rename = "groupName")]
    pub group_name: String,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    #[serde(rename = "hallId")]
    pub hall_id: HallId,
    pub status: SessionStatus,
    #[serde(rename = "isManual")]
    pub is_manual: bool,
    #[serde(rename = "isRescheduled")]
    pub is_rescheduled: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub notes: Option<String>,
    #[serde(rename = "employeeIds", default)]
    pub employee_ids: Vec<EmployeeId>,
    #[serde(rename = "isEmployeeAssignmentOverridden", default)]
    pub is_employee_assignment_overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionItem {
    pub id: AuthSessionId,
    #[serde(deserialize_with = "Option::deserialize")]
    pub browser: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub os: Option<String>,
    pub platform: DevicePlatform,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ip: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    #[serde(rename = "lastSeenAt")]
    pub last_seen_at: Instant,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionJournalResponse {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    pub group: ScheduleGroupSchema,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    pub hall: ScheduleHallSchema,
    pub coaches: Vec<ScheduleCoachSchema>,
    pub status: SessionStatus,
    #[serde(rename = "hasStarted")]
    pub has_started: bool,
    pub participants: Vec<JournalParticipantSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionListResponse {
    pub items: Vec<SessionItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetChannelEnabledRequest {
    pub id: ChannelIntegrationId,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetClientAppEnabledRequest {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetGroupDisciplinesRequest {
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
    #[serde(rename = "disciplineIds")]
    pub discipline_ids: Vec<DisciplineId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetGroupEmployeesRequest {
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
    #[serde(rename = "employeeIds")]
    pub employee_ids: Vec<EmployeeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetGroupScheduleRequest {
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
    #[serde(rename = "effectiveFrom", default)]
    pub effective_from: Option<LocalDate>,
    #[serde(default)]
    pub slots: Vec<ScheduleSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetMedicalCertificateRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "validUntil")]
    pub valid_until: LocalDate,
    #[serde(rename = "uploadId", default)]
    pub upload_id: Option<UploadId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetSessionEmployeesRequest {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "employeeIds")]
    pub employee_ids: Vec<EmployeeId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignUpRequest {
    #[serde(rename = "companyName")]
    pub company_name: NonBlankName,
    #[serde(rename = "userName")]
    pub user_name: NonBlankName,
    pub login: String,
    pub password: String,
    pub timezone: TimeZoneId,
    pub currency: Currency,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SportCatalogNamesSchema {
    pub ru: String,
    pub en: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SportCatalogDisciplineSchema {
    pub key: String,
    pub names: SportCatalogNamesSchema,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SportCatalogSportSchema {
    pub key: String,
    pub names: SportCatalogNamesSchema,
    pub disciplines: Vec<SportCatalogDisciplineSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SportCatalogResponse {
    pub sports: Vec<SportCatalogSportSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelpArticleLinkSchema {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelpSectionSchema {
    pub title: String,
    pub articles: Vec<HelpArticleLinkSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelpListResponse {
    pub sections: Vec<HelpSectionSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelpArticleResponse {
    pub id: String,
    pub title: String,
    pub section: String,
    pub markdown: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwitchBranchRequest {
    #[serde(rename = "branchId")]
    pub branch_id: BranchId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TariffPlanListRequest {
    #[serde(rename = "includeArchived", default)]
    pub include_archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TariffPlanSchema {
    pub id: TariffPlanId,
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub sessions: Option<i32>,
    #[serde(rename = "durationValue")]
    pub duration_value: i32,
    #[serde(rename = "durationUnit")]
    pub duration_unit: DurationUnit,
    pub price: Money,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TariffPlanListResponse {
    pub tariffs: Vec<TariffPlanSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskDetailRequest {
    #[serde(rename = "taskId")]
    pub task_id: TaskId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskDetailResponse {
    pub id: TaskId,
    #[serde(rename = "createdBy", deserialize_with = "Option::deserialize")]
    pub created_by: Option<EmployeeId>,
    #[serde(rename = "createdByName", deserialize_with = "Option::deserialize")]
    pub created_by_name: Option<String>,
    #[serde(rename = "assigneeId", deserialize_with = "Option::deserialize")]
    pub assignee_id: Option<EmployeeId>,
    #[serde(rename = "assigneeName", deserialize_with = "Option::deserialize")]
    pub assignee_name: Option<String>,
    #[serde(rename = "clientId", deserialize_with = "Option::deserialize")]
    pub client_id: Option<ClientId>,
    #[serde(rename = "clientName", deserialize_with = "Option::deserialize")]
    pub client_name: Option<String>,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    #[serde(rename = "dueDate", deserialize_with = "Option::deserialize")]
    pub due_date: Option<Instant>,
    #[serde(rename = "dueDateEnd", deserialize_with = "Option::deserialize")]
    pub due_date_end: Option<Instant>,
    #[serde(rename = "completedAt", deserialize_with = "Option::deserialize")]
    pub completed_at: Option<Instant>,
    #[serde(rename = "createdAt")]
    pub created_at: Instant,
    pub attachments: Vec<UploadResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskListItemSchema {
    pub id: TaskId,
    pub title: String,
    #[serde(rename = "assigneeId", deserialize_with = "Option::deserialize")]
    pub assignee_id: Option<EmployeeId>,
    #[serde(rename = "assigneeName", deserialize_with = "Option::deserialize")]
    pub assignee_name: Option<String>,
    #[serde(rename = "clientId", deserialize_with = "Option::deserialize")]
    pub client_id: Option<ClientId>,
    #[serde(rename = "clientName", deserialize_with = "Option::deserialize")]
    pub client_name: Option<String>,
    pub status: TaskStatus,
    #[serde(rename = "dueDate", deserialize_with = "Option::deserialize")]
    pub due_date: Option<Instant>,
    #[serde(rename = "dueDateEnd", deserialize_with = "Option::deserialize")]
    pub due_date_end: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskListRequest {
    #[serde(rename = "onlyMine", default)]
    pub only_mine: bool,
    #[serde(default)]
    pub statuses: Vec<TaskStatus>,
    #[serde(rename = "dueDateFrom", default)]
    pub due_date_from: Option<Instant>,
    #[serde(rename = "dueDateTo", default)]
    pub due_date_to: Option<Instant>,
    #[serde(rename = "clientId", default)]
    pub client_id: Option<ClientId>,
    #[serde(rename = "searchText", default)]
    pub search_text: Option<String>,
    #[serde(default = "default_task_list_request_limit")]
    pub limit: i32,
    #[serde(default)]
    pub offset: i32,
}

fn default_task_list_request_limit() -> i32 {
    50
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskListResponse {
    pub tasks: Vec<TaskListItemSchema>,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerminateEmployeeSessionRequest {
    #[serde(rename = "employeeId")]
    pub employee_id: EmployeeId,
    #[serde(rename = "sessionId")]
    pub session_id: AuthSessionId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerminateSessionRequest {
    #[serde(rename = "sessionId")]
    pub session_id: AuthSessionId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TodaySessionItem {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "groupName")]
    pub group_name: String,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    #[serde(rename = "hallName")]
    pub hall_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TodaySessionsResponse {
    pub date: LocalDate,
    pub sessions: Vec<TodaySessionItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopUpAdvanceRequest {
    #[serde(rename = "clientId")]
    pub client_id: ClientId,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    pub payment: PaymentInput,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransferCashRequest {
    #[serde(rename = "fromCashAccountId")]
    pub from_cash_account_id: CashAccountId,
    #[serde(rename = "toCashAccountId")]
    pub to_cash_account_id: CashAccountId,
    pub amount: Money,
    #[serde(rename = "occurredOn")]
    pub occurred_on: LocalDate,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriageMessageSchema {
    pub id: InboundReceiptId,
    pub body: String,
    #[serde(rename = "receivedAt")]
    pub received_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriageChatMessagesResponse {
    pub messages: Vec<TriageMessageSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnassignTaskRequest {
    #[serde(rename = "taskIds")]
    pub task_ids: Vec<TaskId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnblockEmployeeRequest {
    #[serde(rename = "employeeId")]
    pub employee_id: EmployeeId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnclosedSessionItem {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    #[serde(rename = "groupName")]
    pub group_name: String,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "endTime")]
    pub end_time: LocalTime,
    #[serde(rename = "hallName")]
    pub hall_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnclosedSessionsResponse {
    pub sessions: Vec<UnclosedSessionItem>,
    pub total: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnfreezeMembershipRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnpaidSessionSchema {
    #[serde(rename = "sessionId")]
    pub session_id: SessionId,
    pub date: LocalDate,
    #[serde(rename = "startTime")]
    pub start_time: LocalTime,
    #[serde(rename = "groupId")]
    pub group_id: GroupId,
    #[serde(rename = "groupName")]
    pub group_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnpaidSessionsRequest {
    #[serde(rename = "membershipId")]
    pub membership_id: MembershipId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnpaidSessionsResponse {
    pub sessions: Vec<UnpaidSessionSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateAttendanceControlSettingsRequest {
    #[serde(rename = "overdueTaskEnabled")]
    pub overdue_task_enabled: bool,
    #[serde(rename = "overdueTaskDelayMinutes")]
    pub overdue_task_delay_minutes: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateAttendanceLabelRequest {
    pub id: AttendanceLabelId,
    pub name: String,
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateChannelIntegrationRequest {
    pub id: ChannelIntegrationId,
    pub name: NonBlankName,
    pub config: ChannelConfigChange,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateClientCardSectionsRequest {
    pub tasks: bool,
    pub notes: bool,
    pub chat: bool,
    pub documents: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateDisciplineRequest {
    pub id: DisciplineId,
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateEmployeeRequest {
    pub id: EmployeeId,
    pub name: NonBlankName,
    #[serde(rename = "phoneNo", default)]
    pub phone_no: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
    #[serde(rename = "roleIds", default)]
    pub role_ids: Vec<RawUuid>,
    #[serde(rename = "grantedPermissions", default)]
    pub granted_permissions: Vec<UserPermission>,
    #[serde(rename = "revokedPermissions", default)]
    pub revoked_permissions: Vec<UserPermission>,
    #[serde(rename = "allBranchesAccess", default = "default_update_employee_request_all_branches_access")]
    pub all_branches_access: bool,
    #[serde(rename = "branchIds", default)]
    pub branch_ids: Vec<BranchId>,
}

fn default_update_employee_request_all_branches_access() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateHallRequest {
    pub id: HallId,
    pub name: NonBlankName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateLeadSourceRequest {
    pub id: LeadSourceId,
    pub name: NonBlankName,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateMedicalCertificateSettingsRequest {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateMeRequest {
    pub name: NonBlankName,
    #[serde(rename = "avatarId", default)]
    pub avatar_id: Option<UploadId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateOrgSettingsRequest {
    pub name: NonBlankName,
    pub timezone: TimeZoneId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateRoleRequest {
    pub id: RawUuid,
    pub name: NonBlankName,
    pub permissions: Vec<UserPermission>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateTariffPlanRequest {
    pub id: TariffPlanId,
    pub name: NonBlankName,
    #[serde(deserialize_with = "Option::deserialize")]
    pub sessions: Option<PositiveInt>,
    #[serde(rename = "durationValue")]
    pub duration_value: PositiveInt,
    #[serde(rename = "durationUnit")]
    pub duration_unit: DurationUnit,
    pub price: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateTaskRequest {
    pub id: TaskId,
    pub title: NonBlankName,
    pub description: String,
    #[serde(rename = "clientId", deserialize_with = "Option::deserialize")]
    pub client_id: Option<ClientId>,
    #[serde(rename = "dueDate", deserialize_with = "Option::deserialize")]
    pub due_date: Option<Instant>,
    #[serde(rename = "dueDateEnd", deserialize_with = "Option::deserialize")]
    pub due_date_end: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateTaskStatusRequest {
    #[serde(rename = "taskIds")]
    pub task_ids: Vec<TaskId>,
    pub status: TaskStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YookassaAmount {
    pub value: String,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YookassaWebhookPayment {
    pub id: String,
    pub status: String,
    pub amount: YookassaAmount,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YookassaWebhook {
    pub r#type: String,
    pub event: String,
    pub object: YookassaWebhookPayment,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminStats {
    pub total: i64,
    pub recent: i64,
    pub negative: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminOrganization {
    pub id: OrgId,
    pub name: String,
    #[serde(rename = "ownerLogin", deserialize_with = "Option::deserialize")]
    pub owner_login: Option<String>,
    pub currency: Currency,
    /// Целое число в минимальных единицах, строкой для точной передачи сумм.
    pub balance: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminUser {
    pub id: UserId,
    pub login: String,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AdminAdjustmentInput as "AdminAdjustmentInput" {
        pub amount: i64,
        pub description: String,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AdminAdjustmentConfirmation as "AdminAdjustmentConfirmation" {
        pub amount: i64,
        pub description: String,
        pub key: RawUuid,
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub currency: Currency,
        pub before: String,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminAdjustment {
    pub currency: Currency,
    pub amount: String,
    pub description: String,
    pub before: String,
    pub after: String,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AdminSeedInput as "AdminSeedInput" {
        #[serde(default, deserialize_with = "crate::support::deserialize_optional_string_enum")]
        pub profile: Option<AdminDemoProfile>,
        #[serde(default)]
        pub seed: Option<i32>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminSeedResult {
    pub clients: i64,
    pub groups: i64,
    pub sessions: i64,
    pub sales: i64,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AdminPasswordInput as "AdminPasswordInput" {
        pub password: String,
        pub confirmation: String,
    }
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AdminRetryInput as "AdminRetryInput" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub scope: AdminRetryScope,
        #[serde(rename = "orgId", default)]
        pub org_id: Option<OrgId>,
        #[serde(rename = "eventId", default)]
        pub event_id: Option<RawUuid>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminRetryResult {
    pub scope: AdminRetryScope,
    #[serde(rename = "orgId", deserialize_with = "Option::deserialize")]
    pub org_id: Option<OrgId>,
    #[serde(rename = "eventId", deserialize_with = "Option::deserialize")]
    pub event_id: Option<RawUuid>,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminRetryPreview {
    pub scope: AdminRetryScope,
    #[serde(rename = "orgId", deserialize_with = "Option::deserialize")]
    pub org_id: Option<OrgId>,
    #[serde(rename = "eventId", deserialize_with = "Option::deserialize")]
    pub event_id: Option<RawUuid>,
    pub count: i64,
    pub confirmation: String,
}

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct AdminRetryConfirmation as "AdminRetryConfirmation" {
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub scope: AdminRetryScope,
        #[serde(rename = "orgId", default)]
        pub org_id: Option<OrgId>,
        #[serde(rename = "eventId", default)]
        pub event_id: Option<RawUuid>,
        pub confirmation: String,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminAuditEntry {
    pub id: RawUuid,
    pub time: Instant,
    pub operator: String,
    pub action: AdminAction,
    pub target: AdminTargetKind,
    #[serde(rename = "orgId", deserialize_with = "Option::deserialize")]
    pub org_id: Option<OrgId>,
    #[serde(rename = "userId", deserialize_with = "Option::deserialize")]
    pub user_id: Option<UserId>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub login: Option<String>,
    #[serde(rename = "eventId", deserialize_with = "Option::deserialize")]
    pub event_id: Option<RawUuid>,
    pub succeeded: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub reason: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub adjustment: Option<AdminAdjustment>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub demo: Option<AdminSeedResult>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub retry: Option<AdminRetryResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantDraftStatus {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "executed")]
    Executed,
    #[serde(rename = "superseded")]
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantImportRowError {
    #[serde(rename = "name_required")]
    NameRequired,
    #[serde(rename = "gender_required")]
    GenderRequired,
    #[serde(rename = "invalid_date")]
    InvalidDate,
    #[serde(rename = "invalid_contact")]
    InvalidContact,
    #[serde(rename = "invalid_field")]
    InvalidField,
    #[serde(rename = "field_required")]
    FieldRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantImportRowStatus {
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "exists")]
    Exists,
    #[serde(rename = "duplicate_in_file")]
    DuplicateInFile,
    #[serde(rename = "possible_duplicate")]
    PossibleDuplicate,
    #[serde(rename = "error")]
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantImportWarning {
    #[serde(rename = "uncertain")]
    Uncertain,
    #[serde(rename = "contact_dropped")]
    ContactDropped,
    #[serde(rename = "possible_duplicate")]
    PossibleDuplicate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantMessageRole {
    #[serde(rename = "user")]
    User,
    #[serde(rename = "assistant")]
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssistantMessageStatus {
    #[serde(rename = "processing")]
    Processing,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BirthdayWindow {
    #[serde(rename = "TODAY")]
    Today,
    #[serde(rename = "TOMORROW")]
    Tomorrow,
    #[serde(rename = "WEEK")]
    Week,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChannelProviderSchema {
    #[serde(rename = "smsc_sms")]
    SmscSms,
    #[serde(rename = "sms_aero_sms")]
    SmsAeroSms,
    #[serde(rename = "telegram_bot")]
    TelegramBot,
    #[serde(rename = "twilio_sms")]
    TwilioSms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClientAppMembershipState {
    #[serde(rename = "INACTIVE")]
    Inactive,
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "CLOSED")]
    Closed,
    #[serde(rename = "REVOKED")]
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DevicePlatform {
    #[serde(rename = "MACOS")]
    Macos,
    #[serde(rename = "WINDOWS")]
    Windows,
    #[serde(rename = "LINUX")]
    Linux,
    #[serde(rename = "IOS")]
    Ios,
    #[serde(rename = "ANDROID")]
    Android,
    #[serde(rename = "OTHER")]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClientState {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "ARCHIVED")]
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClientImportCommitResponseStatus {
    #[serde(rename = "OK")]
    Ok,
    #[serde(rename = "ERROR")]
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClientSortField {
    #[serde(rename = "NAME")]
    Name,
    #[serde(rename = "BALANCE")]
    Balance,
    #[serde(rename = "BIRTHDAY")]
    Birthday,
    #[serde(rename = "NEXT_BIRTHDAY")]
    NextBirthday,
    #[serde(rename = "MEDICAL_CERTIFICATE")]
    MedicalCertificate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SortDirectionSchema {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MedicalCertificateFilter {
    #[serde(rename = "MISSING")]
    Missing,
    #[serde(rename = "EXPIRING")]
    Expiring,
    #[serde(rename = "EXPIRED")]
    Expired,
    #[serde(rename = "PENDING")]
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EmailConfirmationStatus {
    #[serde(rename = "confirmed")]
    Confirmed,
    #[serde(rename = "already_confirmed")]
    AlreadyConfirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeliveryStateSchema {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "SENT")]
    Sent,
    #[serde(rename = "FAILED")]
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EmployeeAccessStatus {
    #[serde(rename = "NO_ACCESS")]
    NoAccess,
    #[serde(rename = "INVITED")]
    Invited,
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "BLOCKED")]
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupClientAttention {
    #[serde(rename = "DEBT")]
    Debt,
    #[serde(rename = "NO_MEMBERSHIP")]
    NoMembership,
    #[serde(rename = "MEMBERSHIP_ENDING")]
    MembershipEnding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InboxFilterSchema {
    #[serde(rename = "ALL")]
    All,
    #[serde(rename = "UNREAD")]
    Unread,
    #[serde(rename = "UNRESOLVED")]
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InboxMessageDirectionSchema {
    #[serde(rename = "INBOUND")]
    Inbound,
    #[serde(rename = "OUTBOUND")]
    Outbound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessEventType {
    MembershipExpired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessNodeType {
    #[serde(rename = "start")]
    Start,
    #[serde(rename = "condition")]
    Condition,
    #[serde(rename = "membership_close")]
    MembershipClose,
    #[serde(rename = "membership_extend")]
    MembershipExtend,
    #[serde(rename = "task_create")]
    TaskCreate,
    #[serde(rename = "notification_send")]
    NotificationSend,
    #[serde(rename = "email_send")]
    EmailSend,
    #[serde(rename = "end")]
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessComparisonField {
    #[serde(rename = "membership_state")]
    MembershipState,
    #[serde(rename = "term_position")]
    TermPosition,
    #[serde(rename = "remaining_sessions")]
    RemainingSessions,
    #[serde(rename = "unlimited")]
    Unlimited,
    #[serde(rename = "freeze_state")]
    FreezeState,
    #[serde(rename = "issuer_present")]
    IssuerPresent,
    #[serde(rename = "issuer_available")]
    IssuerAvailable,
    #[serde(rename = "client_email_present")]
    ClientEmailPresent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessComparisonOperator {
    #[serde(rename = "eq")]
    Eq,
    #[serde(rename = "ne")]
    Ne,
    #[serde(rename = "lt")]
    Lt,
    #[serde(rename = "le")]
    Le,
    #[serde(rename = "gt")]
    Gt,
    #[serde(rename = "ge")]
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessComparisonValueType {
    #[serde(rename = "boolean")]
    Boolean,
    #[serde(rename = "number")]
    Number,
    #[serde(rename = "membership_state")]
    MembershipState,
    #[serde(rename = "term_position")]
    TermPosition,
    #[serde(rename = "freeze_state")]
    FreezeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessMembershipState {
    #[serde(rename = "INACTIVE")]
    Inactive,
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "CLOSED")]
    Closed,
    #[serde(rename = "REVOKED")]
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessFreezeState {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "SCHEDULED")]
    Scheduled,
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "EXPIRED")]
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessTextField {
    #[serde(rename = "client_name")]
    ClientName,
    #[serde(rename = "membership_name")]
    MembershipName,
    #[serde(rename = "remaining_sessions")]
    RemainingSessions,
    #[serde(rename = "membership_end_date")]
    MembershipEndDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessTaskAssigneeType {
    #[serde(rename = "unassigned")]
    Unassigned,
    #[serde(rename = "employee")]
    Employee,
    #[serde(rename = "issuer")]
    Issuer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessNotificationRecipientType {
    #[serde(rename = "employee")]
    Employee,
    #[serde(rename = "issuer")]
    Issuer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessEmailRecipientType {
    #[serde(rename = "client_primary_email")]
    ClientPrimaryEmail,
    #[serde(rename = "employee")]
    Employee,
    #[serde(rename = "issuer")]
    Issuer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessIssueScope {
    #[serde(rename = "process")]
    Process,
    #[serde(rename = "node")]
    Node,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessOutput {
    #[serde(rename = "next")]
    Next,
    #[serde(rename = "onTrue")]
    OnTrue,
    #[serde(rename = "onFalse")]
    OnFalse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BusinessProcessEmailStatus {
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "SENT")]
    Sent,
    #[serde(rename = "FAILED")]
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExportFormat {
    #[serde(rename = "csv")]
    Csv,
    #[serde(rename = "xlsx")]
    Xlsx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReportBetter {
    #[serde(rename = "up")]
    Up,
    #[serde(rename = "down")]
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResendEmailStatus {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "already_confirmed")]
    AlreadyConfirmed,
    #[serde(rename = "rate_limited")]
    RateLimited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionColorKey {
    #[serde(rename = "ORANGE")]
    Orange,
    #[serde(rename = "PURPLE")]
    Purple,
    #[serde(rename = "STEEL")]
    Steel,
    #[serde(rename = "CYAN")]
    Cyan,
    #[serde(rename = "GREEN")]
    Green,
    #[serde(rename = "LIME")]
    Lime,
    #[serde(rename = "LILAC")]
    Lilac,
    #[serde(rename = "GREY")]
    Grey,
    #[serde(rename = "UNKNOWN")]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminDirection {
    #[serde(rename = "CREDIT")]
    Credit,
    #[serde(rename = "DEBIT")]
    Debit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminDemoProfile {
    #[serde(rename = "SMALL")]
    Small,
    #[serde(rename = "MEDIUM")]
    Medium,
    #[serde(rename = "LARGE")]
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminRetryScope {
    #[serde(rename = "EVENT")]
    Event,
    #[serde(rename = "ORGANIZATION")]
    Organization,
    #[serde(rename = "PLATFORM")]
    Platform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminAction {
    #[serde(rename = "CREDIT")]
    Credit,
    #[serde(rename = "DEBIT")]
    Debit,
    #[serde(rename = "SEED")]
    Seed,
    #[serde(rename = "RESET_PASSWORD")]
    ResetPassword,
    #[serde(rename = "RETRY_FAILED")]
    RetryFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdminTargetKind {
    #[serde(rename = "ORGANIZATION")]
    Organization,
    #[serde(rename = "USER")]
    User,
    #[serde(rename = "EVENT")]
    Event,
    #[serde(rename = "PLATFORM")]
    Platform,
    #[serde(rename = "UNKNOWN")]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AssistantBlock {
    #[serde(rename = "client_created")]
    ClientCreated(AssistantBlockClientCreated),
    #[serde(rename = "client_draft")]
    ClientDraft(AssistantBlockClientDraft),
    #[serde(rename = "import_completed")]
    ImportCompleted(AssistantBlockImportCompleted),
    #[serde(rename = "import_draft")]
    ImportDraft(AssistantBlockImportDraft),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChannelConfigChange {
    #[serde(rename = "sms_aero_sms")]
    SmsAeroSms(ChannelConfigChangeSmsAeroSms),
    #[serde(rename = "smsc_sms")]
    SmscSms(ChannelConfigChangeSmscSms),
    #[serde(rename = "telegram_bot")]
    TelegramBot(ChannelConfigChangeTelegramBot),
    #[serde(rename = "twilio_sms")]
    TwilioSms(ChannelConfigChangeTwilioSms),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChannelSettingsSchema {
    #[serde(rename = "sms_aero_sms")]
    SmsAeroSms(ChannelSettingsSchemaSmsAeroSms),
    #[serde(rename = "smsc_sms")]
    SmscSms(ChannelSettingsSchemaSmscSms),
    #[serde(rename = "telegram_bot")]
    TelegramBot(ChannelSettingsSchemaTelegramBot),
    #[serde(rename = "twilio_sms")]
    TwilioSms(ChannelSettingsSchemaTwilioSms),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MedicalCertificateStateSchema {
    #[serde(rename = "expired")]
    Expired(MedicalCertificateStateSchemaExpired),
    #[serde(rename = "missing")]
    Missing(MedicalCertificateStateSchemaMissing),
    #[serde(rename = "valid")]
    Valid(MedicalCertificateStateSchemaValid),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ImportTarget {
    #[serde(rename = "balance")]
    Balance(ImportTargetBalance),
    #[serde(rename = "birthday")]
    Birthday(ImportTargetBirthday),
    #[serde(rename = "custom_field")]
    CustomField(ImportTargetCustomField),
    #[serde(rename = "gender")]
    Gender(ImportTargetGender),
    #[serde(rename = "lead_source")]
    LeadSource(ImportTargetLeadSource),
    #[serde(rename = "name")]
    Name(ImportTargetName),
    #[serde(rename = "skip")]
    Skip(ImportTargetSkip),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum LeadSourceAction {
    #[serde(rename = "create_new")]
    CreateNew(LeadSourceActionCreateNew),
    #[serde(rename = "skip")]
    Skip(LeadSourceActionSkip),
    #[serde(rename = "use_existing")]
    UseExisting(LeadSourceActionUseExisting),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ClientListMembershipState {
    #[serde(rename = "active")]
    Active(ClientListMembershipStateActive),
    #[serde(rename = "inactive")]
    Inactive(ClientListMembershipStateInactive),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MessageSchema {
    #[serde(rename = "inbound")]
    Inbound(MessageSchemaInbound),
    #[serde(rename = "outbound")]
    Outbound(MessageSchemaOutbound),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NewChannelConfig {
    #[serde(rename = "sms_aero_sms")]
    SmsAeroSms(NewChannelConfigSmsAeroSms),
    #[serde(rename = "smsc_sms")]
    SmscSms(NewChannelConfigSmscSms),
    #[serde(rename = "telegram_bot")]
    TelegramBot(NewChannelConfigTelegramBot),
    #[serde(rename = "twilio_sms")]
    TwilioSms(NewChannelConfigTwilioSms),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DashboardWidget {
    #[serde(rename = "birthdays")]
    Birthdays(DashboardWidgetBirthdays),
    #[serde(rename = "debtors")]
    Debtors(DashboardWidgetDebtors),
    #[serde(rename = "sessions")]
    Sessions(DashboardWidgetSessions),
    #[serde(rename = "unclosedSessions")]
    UnclosedSessions(DashboardWidgetUnclosedSessions),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum InboxItemSchema {
    #[serde(rename = "client")]
    Client(InboxItemSchemaClient),
    #[serde(rename = "unresolved")]
    Unresolved(InboxItemSchemaUnresolved),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MembershipEventSchema {
    #[serde(rename = "activated")]
    Activated(MembershipEventSchemaActivated),
    #[serde(rename = "close_notified")]
    CloseNotified(MembershipEventSchemaCloseNotified),
    #[serde(rename = "closed")]
    Closed(MembershipEventSchemaClosed),
    #[serde(rename = "debit_reversed")]
    DebitReversed(MembershipEventSchemaDebitReversed),
    #[serde(rename = "debited")]
    Debited(MembershipEventSchemaDebited),
    #[serde(rename = "extended")]
    Extended(MembershipEventSchemaExtended),
    #[serde(rename = "frozen")]
    Frozen(MembershipEventSchemaFrozen),
    #[serde(rename = "issued")]
    Issued(MembershipEventSchemaIssued),
    #[serde(rename = "revoked")]
    Revoked(MembershipEventSchemaRevoked),
    #[serde(rename = "unfrozen")]
    Unfrozen(MembershipEventSchemaUnfrozen),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MembershipStateSchema {
    #[serde(rename = "active")]
    Active(MembershipStateSchemaActive),
    #[serde(rename = "closed")]
    Closed(MembershipStateSchemaClosed),
    #[serde(rename = "inactive")]
    Inactive(MembershipStateSchemaInactive),
    #[serde(rename = "revoked")]
    Revoked(MembershipStateSchemaRevoked),
}

/// Типизированное значение сравнения.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessComparisonValue {
    #[serde(rename = "boolean")]
    Boolean(BusinessProcessComparisonValueBoolean),
    #[serde(rename = "number")]
    Number(BusinessProcessComparisonValueNumber),
    #[serde(rename = "membership_state")]
    MembershipState(BusinessProcessComparisonValueMembershipState),
    #[serde(rename = "term_position")]
    TermPosition(BusinessProcessComparisonValueTermPosition),
    #[serde(rename = "freeze_state")]
    FreezeState(BusinessProcessComparisonValueFreezeState),
}

/// Фрагмент шаблона текста.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessTextFragment {
    #[serde(rename = "text")]
    Text(BusinessProcessTextFragmentText),
    #[serde(rename = "field")]
    Field(BusinessProcessTextFragmentField),
}

/// Условие шлюза в черновике.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessDraftCondition {
    #[serde(rename = "all")]
    All(BusinessProcessDraftConditionAll),
    #[serde(rename = "any")]
    Any(BusinessProcessDraftConditionAny),
    #[serde(rename = "compare")]
    Compare(BusinessProcessDraftConditionCompare),
}

/// Настройка исполнителя задачи.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessDraftTaskAssignee {
    #[serde(rename = "unassigned")]
    Unassigned(BusinessProcessDraftTaskAssigneeUnassigned),
    #[serde(rename = "employee")]
    Employee(BusinessProcessDraftTaskAssigneeEmployee),
    #[serde(rename = "issuer")]
    Issuer(BusinessProcessDraftTaskAssigneeIssuer),
}

/// Получатель внутреннего уведомления.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessDraftNotificationRecipient {
    #[serde(rename = "employee")]
    Employee(BusinessProcessDraftNotificationRecipientEmployee),
    #[serde(rename = "issuer")]
    Issuer(BusinessProcessDraftNotificationRecipientIssuer),
}

/// Получатель письма.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessDraftEmailRecipient {
    #[serde(rename = "client_primary_email")]
    ClientPrimaryEmail(BusinessProcessDraftEmailRecipientClientPrimaryEmail),
    #[serde(rename = "employee")]
    Employee(BusinessProcessDraftEmailRecipientEmployee),
    #[serde(rename = "issuer")]
    Issuer(BusinessProcessDraftEmailRecipientIssuer),
}

/// Узел редактируемого графа с незавершёнными настройками.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessDraftNode {
    #[serde(rename = "start")]
    Start(BusinessProcessDraftNodeStart),
    #[serde(rename = "condition")]
    Condition(BusinessProcessDraftNodeCondition),
    #[serde(rename = "membership_close")]
    MembershipClose(BusinessProcessDraftNodeMembershipClose),
    #[serde(rename = "membership_extend")]
    MembershipExtend(BusinessProcessDraftNodeMembershipExtend),
    #[serde(rename = "task_create")]
    TaskCreate(BusinessProcessDraftNodeTaskCreate),
    #[serde(rename = "notification_send")]
    NotificationSend(BusinessProcessDraftNodeNotificationSend),
    #[serde(rename = "email_send")]
    EmailSend(BusinessProcessDraftNodeEmailSend),
    #[serde(rename = "end")]
    End(BusinessProcessDraftNodeEnd),
}

/// Условие шлюза в опубликованном графе.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessPublishedCondition {
    #[serde(rename = "all")]
    All(BusinessProcessPublishedConditionAll),
    #[serde(rename = "any")]
    Any(BusinessProcessPublishedConditionAny),
    #[serde(rename = "compare")]
    Compare(BusinessProcessPublishedConditionCompare),
}

/// Настройка исполнителя задачи.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessPublishedTaskAssignee {
    #[serde(rename = "unassigned")]
    Unassigned(BusinessProcessPublishedTaskAssigneeUnassigned),
    #[serde(rename = "employee")]
    Employee(BusinessProcessPublishedTaskAssigneeEmployee),
    #[serde(rename = "issuer")]
    Issuer(BusinessProcessPublishedTaskAssigneeIssuer),
}

/// Получатель внутреннего уведомления.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessPublishedNotificationRecipient {
    #[serde(rename = "employee")]
    Employee(BusinessProcessPublishedNotificationRecipientEmployee),
    #[serde(rename = "issuer")]
    Issuer(BusinessProcessPublishedNotificationRecipientIssuer),
}

/// Получатель письма.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessPublishedEmailRecipient {
    #[serde(rename = "client_primary_email")]
    ClientPrimaryEmail(BusinessProcessPublishedEmailRecipientClientPrimaryEmail),
    #[serde(rename = "employee")]
    Employee(BusinessProcessPublishedEmailRecipientEmployee),
    #[serde(rename = "issuer")]
    Issuer(BusinessProcessPublishedEmailRecipientIssuer),
}

/// Узел опубликованного графа.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessPublishedNode {
    #[serde(rename = "start")]
    Start(BusinessProcessPublishedNodeStart),
    #[serde(rename = "condition")]
    Condition(BusinessProcessPublishedNodeCondition),
    #[serde(rename = "membership_close")]
    MembershipClose(BusinessProcessPublishedNodeMembershipClose),
    #[serde(rename = "membership_extend")]
    MembershipExtend(BusinessProcessPublishedNodeMembershipExtend),
    #[serde(rename = "task_create")]
    TaskCreate(BusinessProcessPublishedNodeTaskCreate),
    #[serde(rename = "notification_send")]
    NotificationSend(BusinessProcessPublishedNodeNotificationSend),
    #[serde(rename = "email_send")]
    EmailSend(BusinessProcessPublishedNodeEmailSend),
    #[serde(rename = "end")]
    End(BusinessProcessPublishedNodeEnd),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum BusinessProcessIssueTarget {
    #[serde(rename = "field")]
    Field(BusinessProcessIssueField),
    #[serde(rename = "output")]
    Output(BusinessProcessIssueOutput),
    #[serde(rename = "node")]
    Node(BusinessProcessIssueNode),
    #[serde(rename = "start")]
    Start(BusinessProcessIssueStart),
    #[serde(rename = "palette")]
    Palette(BusinessProcessIssuePalette),
}

/// Рассчитанный эффект узла.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BusinessProcessPreviewOutcome {
    #[serde(rename = "start")]
    Start(BusinessProcessPreviewOutcomeStart),
    #[serde(rename = "condition")]
    Condition(BusinessProcessPreviewOutcomeCondition),
    #[serde(rename = "membership_close")]
    MembershipClose(BusinessProcessPreviewOutcomeMembershipClose),
    #[serde(rename = "membership_extend")]
    MembershipExtend(BusinessProcessPreviewOutcomeMembershipExtend),
    #[serde(rename = "task_create")]
    TaskCreate(BusinessProcessPreviewOutcomeTaskCreate),
    #[serde(rename = "notification_send")]
    NotificationSend(BusinessProcessPreviewOutcomeNotificationSend),
    #[serde(rename = "email_send")]
    EmailSend(BusinessProcessPreviewOutcomeEmailSend),
    #[serde(rename = "end")]
    End(BusinessProcessPreviewOutcomeEnd),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NotificationSubjectSchema {
    #[serde(rename = "client")]
    Client(NotificationSubjectSchemaClient),
    #[serde(rename = "group")]
    Group(NotificationSubjectSchemaGroup),
    #[serde(rename = "business_process_run")]
    BusinessProcessRun(NotificationSubjectSchemaBusinessProcessRun),
    #[serde(rename = "none")]
    None(NotificationSubjectSchemaNone),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ParticipantDebitStateSchema {
    #[serde(rename = "debited")]
    Debited(ParticipantDebitStateSchemaDebited),
    #[serde(rename = "no_membership")]
    NoMembership(ParticipantDebitStateSchemaNoMembership),
    #[serde(rename = "not_debited")]
    NotDebited(ParticipantDebitStateSchemaNotDebited),
    #[serde(rename = "will_debit")]
    WillDebit(ParticipantDebitStateSchemaWillDebit),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ReportValue {
    #[serde(rename = "amount")]
    Amount(ReportValueAmount),
    #[serde(rename = "count")]
    Count(ReportValueCount),
    #[serde(rename = "percent")]
    Percent(ReportValuePercent),
}
