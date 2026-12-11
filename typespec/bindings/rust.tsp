// Привязки типов спеки к типам крейта athletica-core (server/crates/core): эти типы не генерируются эмиттером axum.
// Полный список привязок сверяет golden-тест `typespec/emitters/axum/test/bindings.test.ts`.
import "../main.tsp";
import "typespec-axum-emitter";

using TypeSpec.Axum;

@@rustType(Athletica.Uuid, "athletica_core::ids::RawUuid");

// Даты и время: Kotlin берёт их из kotlinx-datetime по базовому scalar'у, Rust — строгие обёртки jiff в формате Kotlin.
@@rustType(Athletica.LocalDate, "athletica_core::time::LocalDate");
@@rustType(Athletica.LocalTime, "athletica_core::time::LocalTime");
@@rustType(Athletica.Instant, "athletica_core::time::Instant");

@@rustType(Athletica.AttendanceLabelId, "athletica_core::ids::AttendanceLabelId");
@@rustType(Athletica.AuthSessionId, "athletica_core::ids::AuthSessionId");
@@rustType(Athletica.BranchId, "athletica_core::ids::BranchId");
@@rustType(Athletica.CashAccountId, "athletica_core::ids::CashAccountId");
@@rustType(Athletica.CashArticleId, "athletica_core::ids::CashArticleId");
@@rustType(Athletica.BusinessProcessRunId, "athletica_core::ids::BusinessProcessRunId");
@@rustType(Athletica.BusinessProcessId, "athletica_core::ids::BusinessProcessId");
@@rustType(Athletica.BusinessProcessVersionId, "athletica_core::ids::BusinessProcessVersionId");
@@rustType(Athletica.BusinessProcessNodeId, "athletica_core::ids::BusinessProcessNodeId");
@@rustType(Athletica.BusinessProcessLayoutNodeId, "athletica_core::ids::BusinessProcessNodeId");
@@rustType(Athletica.BusinessProcessStepId, "athletica_core::ids::BusinessProcessStepId");
@@rustType(Athletica.BusinessProcessFailureId, "athletica_core::ids::BusinessProcessFailureId");
@@rustType(Athletica.BusinessProcessRunState, "athletica_core::enums::BusinessProcessRunState");
@@rustType(Athletica.BusinessProcessStepState, "athletica_core::enums::BusinessProcessStepState");
@@rustType(Athletica.NotificationId, "athletica_core::ids::NotificationId");
@@rustType(Athletica.OrgEmailId, "athletica_core::ids::OrgEmailId");
@@strictJson(Athletica.BusinessProcessCreateRequest);
@@strictJson(Athletica.BusinessProcessSaveDraftRequest);
@@strictJson(Athletica.BusinessProcessPreviewRequest);
@@strictJson(Athletica.BusinessProcessPublishRequest);
@@strictJson(Athletica.BusinessProcessDisableRequest);
@@strictJson(Athletica.BusinessProcessRetryRequest);
@@strictJson(Athletica.BusinessProcessInstallTemplateRequest);
@@strictJson(Athletica.BusinessProcessPublishedDefinition);
@@rustType(Athletica.ChannelIntegrationId, "athletica_core::ids::ChannelIntegrationId");
@@rustType(Athletica.ClientAppSessionId, "athletica_core::ids::ClientAppSessionId");
@@rustType(Athletica.ClientContactId, "athletica_core::ids::ClientContactId");
@@rustType(Athletica.ClientDocId, "athletica_core::ids::ClientDocId");
@@rustType(Athletica.ClientId, "athletica_core::ids::ClientId");
@@rustType(Athletica.ClientNoteId, "athletica_core::ids::ClientNoteId");
@@rustType(Athletica.DashboardWidgetId, "athletica_core::ids::DashboardWidgetId");
@@rustType(Athletica.DisciplineId, "athletica_core::ids::DisciplineId");
@@rustType(Athletica.EmployeeId, "athletica_core::ids::EmployeeId");
@@rustType(Athletica.GroupId, "athletica_core::ids::GroupId");
@@rustType(Athletica.HallId, "athletica_core::ids::HallId");
@@rustType(Athletica.InboundReceiptId, "athletica_core::ids::InboundReceiptId");
@@rustType(Athletica.LeadSourceId, "athletica_core::ids::LeadSourceId");
@@rustType(Athletica.LedgerTransactionId, "athletica_core::ids::LedgerTransactionId");
@@rustType(Athletica.MembershipId, "athletica_core::ids::MembershipId");
@@rustType(Athletica.MessageId, "athletica_core::ids::MessageId");
@@rustType(Athletica.OrgId, "athletica_core::ids::OrgId");
@@rustType(Athletica.SaleId, "athletica_core::ids::SaleId");
@@rustType(Athletica.SaleItemId, "athletica_core::ids::SaleItemId");
@@rustType(Athletica.ScheduleWidgetId, "athletica_core::ids::ScheduleWidgetId");
@@rustType(Athletica.SessionId, "athletica_core::ids::SessionId");
@@rustType(Athletica.TariffPlanId, "athletica_core::ids::TariffPlanId");
@@rustType(Athletica.UploadId, "athletica_core::ids::UploadId");
@@rustType(Athletica.UserId, "athletica_core::ids::UserId");
@@rustType(Athletica.TaskId, "athletica_core::ids::TaskId");

// Деньги и value-классы с инвариантами: проверка в сериализаторе smart constructor'а.
@@rustType(Athletica.Money, "athletica_core::money::Money");
@@rustType(Athletica.Currency, "athletica_core::money::Currency");
@@rustType(Athletica.CustomFieldKey, "athletica_core::values::CustomFieldKey");
@@rustType(Athletica.ClientNoteText, "athletica_core::values::ClientNoteText");
@@rustType(Athletica.NonBlankName, "athletica_core::values::NonBlankName");
@@rustType(Athletica.TimeZoneId, "athletica_core::values::TimeZoneId");
@@rustType(Athletica.PositiveInt, "athletica_core::values::PositiveInt");
@@rustType(Athletica.WidgetHorizon, "athletica_core::values::WidgetHorizon");

// Доменные типы core, которые схемы используют напрямую.
@@rustType(Athletica.DateRange, "athletica_core::period::DateRange");
@@rustType(Athletica.Validity, "athletica_core::period::Validity");
@@rustType(Athletica.DayOfWeek, "athletica_core::enums::DayOfWeek");
@@rustType(Athletica.Gender, "athletica_core::enums::Gender");
@@rustType(Athletica.ActivationMode, "athletica_core::enums::ActivationMode");
@@rustType(Athletica.ActivationReason, "athletica_core::enums::ActivationReason");
@@rustType(Athletica.CloseMode, "athletica_core::enums::CloseMode");
@@rustType(Athletica.CloseReason, "athletica_core::enums::CloseReason");
@@rustType(Athletica.DurationUnit, "athletica_core::enums::DurationUnit");
@@rustType(Athletica.EndingSoonReason, "athletica_core::enums::EndingSoonReason");
@@rustType(Athletica.FreezeStatus, "athletica_core::enums::FreezeStatus");
@@rustType(Athletica.TermPosition, "athletica_core::enums::TermPosition");
@@rustType(Athletica.UnfreezeReason, "athletica_core::enums::UnfreezeReason");
@@rustType(Athletica.AttendanceLabelScope, "athletica_core::enums::AttendanceLabelScope");
@@rustType(Athletica.AttendancePresence, "athletica_core::enums::AttendancePresence");
@@rustType(Athletica.ParticipationKind, "athletica_core::enums::ParticipationKind");
@@rustType(Athletica.CashAccountKind, "athletica_core::enums::CashAccountKind");
@@rustType(Athletica.CashDirection, "athletica_core::enums::CashDirection");
@@rustType(Athletica.LedgerKind, "athletica_core::enums::LedgerKind");
@@rustType(Athletica.SaleItemKind, "athletica_core::enums::SaleItemKind");
@@rustType(Athletica.SalePaymentState, "athletica_core::enums::SalePaymentState");
@@rustType(Athletica.ClientAppAccessStatus, "athletica_core::enums::ClientAppAccessStatus");
@@rustType(Athletica.ContactType, "athletica_core::enums::ContactType");
@@rustType(Athletica.OrgBalanceOperationType, "athletica_core::enums::OrgBalanceOperationType");
@@rustType(Athletica.SessionStatus, "athletica_core::enums::SessionStatus");
@@rustType(Athletica.TaskStatus, "athletica_core::enums::TaskStatus");
@@rustType(Athletica.UserPermission, "athletica_core::permissions::UserPermission");

// Дискриминированные union'ы core: вместе с ними не генерируются и их варианты.
@@rustType(Athletica.CustomFieldValue, "athletica_core::customfields::CustomFieldValue");
@@rustType(Athletica.CustomFieldDefinition, "athletica_core::customfields::CustomFieldDefinition");

@@strictJson(Athletica.PlatformAdmin.AdminAdjustmentInput);
@@strictJson(Athletica.PlatformAdmin.AdminAdjustmentConfirmation);
@@strictJson(Athletica.PlatformAdmin.AdminSeedInput);
@@strictJson(Athletica.PlatformAdmin.AdminPasswordInput);
@@strictJson(Athletica.PlatformAdmin.AdminRetryInput);
@@strictJson(Athletica.PlatformAdmin.AdminRetryConfirmation);
