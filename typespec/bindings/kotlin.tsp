// Привязки типов спеки к классам AthleticaCRM: эти типы не генерируются, код ссылается на готовые классы server (core).
import "../main.tsp";
import "typespec-ktor-emitter";

using TypeSpec.Ktor;

@@kotlinType(Athletica.Uuid, "kotlin.uuid.Uuid");
@@kotlinType(Athletica.AttendanceLabelId, "org.athletica.crm.core.entityids.AttendanceLabelId");
@@kotlinType(Athletica.AuthSessionId, "org.athletica.crm.core.entityids.AuthSessionId");
@@kotlinType(Athletica.BranchId, "org.athletica.crm.core.entityids.BranchId");
@@kotlinType(Athletica.CashAccountId, "org.athletica.crm.core.entityids.CashAccountId");
@@kotlinType(Athletica.CashArticleId, "org.athletica.crm.core.entityids.CashArticleId");
@@kotlinType(Athletica.ChannelIntegrationId, "org.athletica.crm.core.entityids.ChannelIntegrationId");
@@kotlinType(Athletica.ClientAppSessionId, "org.athletica.crm.core.entityids.ClientAppSessionId");
@@kotlinType(Athletica.ClientContactId, "org.athletica.crm.core.entityids.ClientContactId");
@@kotlinType(Athletica.ClientDocId, "org.athletica.crm.core.entityids.ClientDocId");
@@kotlinType(Athletica.ClientId, "org.athletica.crm.core.entityids.ClientId");
@@kotlinType(Athletica.ClientNoteId, "org.athletica.crm.core.entityids.ClientNoteId");
@@kotlinType(Athletica.DashboardWidgetId, "org.athletica.crm.core.entityids.DashboardWidgetId");
@@kotlinType(Athletica.DisciplineId, "org.athletica.crm.core.entityids.DisciplineId");
@@kotlinType(Athletica.EmployeeId, "org.athletica.crm.core.entityids.EmployeeId");
@@kotlinType(Athletica.GroupId, "org.athletica.crm.core.entityids.GroupId");
@@kotlinType(Athletica.HallId, "org.athletica.crm.core.entityids.HallId");
@@kotlinType(Athletica.InboundReceiptId, "org.athletica.crm.core.entityids.InboundReceiptId");
@@kotlinType(Athletica.LeadSourceId, "org.athletica.crm.core.entityids.LeadSourceId");
@@kotlinType(Athletica.LedgerTransactionId, "org.athletica.crm.core.entityids.LedgerTransactionId");
@@kotlinType(Athletica.MembershipId, "org.athletica.crm.core.entityids.MembershipId");
@@kotlinType(Athletica.MessageId, "org.athletica.crm.core.entityids.MessageId");
@@kotlinType(Athletica.OrgId, "org.athletica.crm.core.entityids.OrgId");
@@kotlinType(Athletica.SaleId, "org.athletica.crm.core.entityids.SaleId");
@@kotlinType(Athletica.SaleItemId, "org.athletica.crm.core.entityids.SaleItemId");
@@kotlinType(Athletica.ScheduleWidgetId, "org.athletica.crm.core.entityids.ScheduleWidgetId");
@@kotlinType(Athletica.SessionId, "org.athletica.crm.core.entityids.SessionId");
@@kotlinType(Athletica.TariffPlanId, "org.athletica.crm.core.entityids.TariffPlanId");
@@kotlinType(Athletica.UploadId, "org.athletica.crm.core.entityids.UploadId");
@@kotlinType(Athletica.UserId, "org.athletica.crm.core.entityids.UserId");
@@kotlinType(Athletica.TaskId, "org.athletica.crm.core.tasks.TaskId");

// Деньги и value-классы с инвариантами: проверка в сериализаторе smart constructor'а.
@@kotlinType(Athletica.Money, "org.athletica.crm.core.money.Money");
@@kotlinType(Athletica.Currency, "org.athletica.crm.core.money.Currency");
@@kotlinType(Athletica.CustomFieldKey, "org.athletica.crm.core.customfields.CustomFieldKey");
@@kotlinType(Athletica.ClientNoteText, "org.athletica.crm.core.clientnotes.ClientNoteText");
@@kotlinType(Athletica.NonBlankName, "org.athletica.crm.core.NonBlankName");
@@kotlinType(Athletica.TimeZoneId, "org.athletica.crm.core.TimeZoneId");
@@kotlinType(Athletica.PositiveInt, "org.athletica.crm.core.PositiveInt");
@@kotlinType(Athletica.WidgetHorizon, "org.athletica.crm.core.widgets.WidgetHorizon");

// Доменные типы core, которые схемы используют напрямую.
@@kotlinType(Athletica.DateRange, "org.athletica.crm.core.DateRange");
@@kotlinType(Athletica.Validity, "org.athletica.crm.core.time.Validity");
@@kotlinType(Athletica.DayOfWeek, "org.athletica.crm.core.DayOfWeek");
@@kotlinType(Athletica.Gender, "org.athletica.crm.core.Gender");
@@kotlinType(Athletica.ActivationMode, "org.athletica.crm.core.subscription.ActivationMode");
@@kotlinType(Athletica.ActivationReason, "org.athletica.crm.core.subscription.ActivationReason");
@@kotlinType(Athletica.CloseMode, "org.athletica.crm.core.subscription.CloseMode");
@@kotlinType(Athletica.CloseReason, "org.athletica.crm.core.subscription.CloseReason");
@@kotlinType(Athletica.DurationUnit, "org.athletica.crm.core.subscription.DurationUnit");
@@kotlinType(Athletica.EndingSoonReason, "org.athletica.crm.core.subscription.EndingSoonReason");
@@kotlinType(Athletica.FreezeStatus, "org.athletica.crm.core.subscription.FreezeStatus");
@@kotlinType(Athletica.TermPosition, "org.athletica.crm.core.subscription.TermPosition");
@@kotlinType(Athletica.UnfreezeReason, "org.athletica.crm.core.subscription.UnfreezeReason");
@@kotlinType(Athletica.AttendanceLabelScope, "org.athletica.crm.core.attendance.AttendanceLabelScope");
@@kotlinType(Athletica.AttendancePresence, "org.athletica.crm.core.attendance.AttendancePresence");
@@kotlinType(Athletica.ParticipationKind, "org.athletica.crm.core.attendance.ParticipationKind");
@@kotlinType(Athletica.CashAccountKind, "org.athletica.crm.core.finance.CashAccountKind");
@@kotlinType(Athletica.CashDirection, "org.athletica.crm.core.finance.CashDirection");
@@kotlinType(Athletica.LedgerKind, "org.athletica.crm.core.finance.LedgerKind");
@@kotlinType(Athletica.SaleItemKind, "org.athletica.crm.core.finance.SaleItemKind");
@@kotlinType(Athletica.SalePaymentState, "org.athletica.crm.core.finance.SalePaymentState");
@@kotlinType(Athletica.ClientAppAccessStatus, "org.athletica.crm.core.clientapp.ClientAppAccessStatus");
@@kotlinType(Athletica.ContactType, "org.athletica.crm.core.contacts.ContactType");
@@kotlinType(Athletica.OrgBalanceOperationType, "org.athletica.crm.core.orgbalance.OrgBalanceOperationType");
@@kotlinType(Athletica.SessionStatus, "org.athletica.crm.core.sessions.SessionStatus");
@@kotlinType(Athletica.TaskStatus, "org.athletica.crm.core.tasks.TaskStatus");
@@kotlinType(Athletica.UserPermission, "org.athletica.crm.core.permissions.UserPermission");

// Дискриминированные union'ы core: вместе с ними не генерируются и их варианты.
@@kotlinType(Athletica.CustomFieldValue, "org.athletica.crm.core.customfields.CustomFieldValue");
@@kotlinType(Athletica.CustomFieldDefinition, "org.athletica.crm.core.customfields.CustomFieldDefinition");
