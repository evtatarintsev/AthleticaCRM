//! Тексты абонементов (`Messages.Membership*`, `DebtSessionsRequired`, `SessionNotUnpaid`, `SessionAlreadyDebited`,
//! `AuditSystemActor`).

use crate::Text;

/// `MembershipNotFound`.
pub const MEMBERSHIP_NOT_FOUND: Text = Text {
    ru: "Абонемент не найден",
    en: "Membership not found",
};

/// `MembershipSaleItemNotFound`.
pub const MEMBERSHIP_SALE_ITEM_NOT_FOUND: Text = Text {
    ru: "Позиция продажи абонемента не найдена",
    en: "Membership sale item not found",
};

/// `MembershipUnlimitedCloseOnLastSession`.
pub const MEMBERSHIP_UNLIMITED_CLOSE_ON_LAST_SESSION: Text = Text {
    ru: "Безлимитный абонемент нельзя закрывать при списании последнего занятия",
    en: "An unlimited membership cannot close on its last session",
};

/// `MembershipDeadlineBeforeIssue`.
pub const MEMBERSHIP_DEADLINE_BEFORE_ISSUE: Text = Text {
    ru: "Крайняя дата активации не может быть раньше даты выдачи",
    en: "The activation deadline cannot be earlier than the issue date",
};

/// `MembershipActivationDateRequired`.
pub const MEMBERSHIP_ACTIVATION_DATE_REQUIRED: Text = Text {
    ru: "Укажите дату активации",
    en: "Specify the activation date",
};

/// `MembershipNotActive`.
pub const MEMBERSHIP_NOT_ACTIVE: Text = Text {
    ru: "Действие доступно только для активного абонемента",
    en: "This action is available only for an active membership",
};

/// `MembershipFinal`.
pub const MEMBERSHIP_FINAL: Text = Text {
    ru: "Абонемент закрыт или отозван, действие недоступно",
    en: "The membership is closed or revoked; the action is unavailable",
};

/// `MembershipChangedConcurrently`.
pub const MEMBERSHIP_CHANGED_CONCURRENTLY: Text = Text {
    ru: "Абонемент изменён параллельно, повторите действие",
    en: "The membership was changed concurrently; please retry",
};

/// `MembershipGroupsRequired`.
pub const MEMBERSHIP_GROUPS_REQUIRED: Text = Text {
    ru: "Выберите хотя бы одну группу, в которой действует абонемент",
    en: "Select at least one group the membership is valid in",
};

/// `MembershipTariffNotFound`.
pub const MEMBERSHIP_TARIFF_NOT_FOUND: Text = Text {
    ru: "Тариф абонемента не найден",
    en: "Membership tariff not found",
};

/// `MembershipGroupNotFound`.
pub const MEMBERSHIP_GROUP_NOT_FOUND: Text = Text {
    ru: "Группа абонемента не найдена",
    en: "Membership group not found",
};

/// `MembershipHasDebits`.
pub const MEMBERSHIP_HAS_DEBITS: Text = Text {
    ru: "С абонемента списаны занятия: сначала верните их, затем отзывайте абонемент",
    en: "Sessions were debited from this membership: return them before revoking it",
};

/// `MembershipDebtExceedsRemaining`.
pub const MEMBERSHIP_DEBT_EXCEEDS_REMAINING: Text = Text {
    ru: "Выбрано больше занятий, чем осталось на абонементе",
    en: "More sessions are selected than the membership has left",
};

/// `MembershipFreezeReasonRequired`.
pub const MEMBERSHIP_FREEZE_REASON_REQUIRED: Text = Text {
    ru: "Укажите причину заморозки",
    en: "Specify the freeze reason",
};

/// `MembershipFreezePeriodInvalid`.
pub const MEMBERSHIP_FREEZE_PERIOD_INVALID: Text = Text {
    ru: "Дата окончания заморозки раньше даты начала",
    en: "The freeze end date is before its start date",
};

/// `MembershipFreezeInPast`.
pub const MEMBERSHIP_FREEZE_IN_PAST: Text = Text {
    ru: "Заморозка не может начинаться в прошлом",
    en: "A freeze cannot start in the past",
};

/// `MembershipFreezeAfterEnd`.
pub const MEMBERSHIP_FREEZE_AFTER_END: Text = Text {
    ru: "Заморозка не может начинаться после окончания абонемента",
    en: "A freeze cannot start after the membership ends",
};

/// `MembershipAlreadyFrozen`.
pub const MEMBERSHIP_ALREADY_FROZEN: Text = Text {
    ru: "У абонемента уже есть заморозка",
    en: "The membership already has a freeze",
};

/// `MembershipNotFrozen`.
pub const MEMBERSHIP_NOT_FROZEN: Text = Text {
    ru: "Абонемент не заморожен",
    en: "The membership is not frozen",
};

/// `MembershipExtensionReasonRequired`.
pub const MEMBERSHIP_EXTENSION_REASON_REQUIRED: Text = Text {
    ru: "Укажите причину продления",
    en: "Specify the extension reason",
};

/// `MembershipExtensionNotLater`.
pub const MEMBERSHIP_EXTENSION_NOT_LATER: Text = Text {
    ru: "Новая дата окончания должна быть позже текущей",
    en: "The new end date must be later than the current one",
};

/// `MembershipExtensionFrozen`.
pub const MEMBERSHIP_EXTENSION_FROZEN: Text = Text {
    ru: "Замороженный абонемент нельзя продлить",
    en: "A frozen membership cannot be extended",
};

/// Новая дата окончания выходит за пределы представимых дат.
pub const MEMBERSHIP_EXTENSION_DATE_OUT_OF_RANGE: Text = Text {
    ru: "Дата окончания после продления вне допустимого диапазона",
    en: "The extended end date is out of range",
};

/// `AuditSystemActor` — автор записи аудита без сотрудника.
pub const AUDIT_SYSTEM_ACTOR: Text = Text {
    ru: "Система",
    en: "System",
};

/// `SessionAlreadyDebited`.
pub const SESSION_ALREADY_DEBITED: Text = Text {
    ru: "Занятие уже списано",
    en: "The session has already been debited",
};

/// `SessionNotUnpaid`.
pub const SESSION_NOT_UNPAID: Text = Text {
    ru: "Занятие не является неоплаченным занятием клиента в группах абонемента",
    en: "The session is not an unpaid session of the client in the membership groups",
};

/// `DebtSessionsRequired`.
pub const DEBT_SESSIONS_REQUIRED: Text = Text {
    ru: "Выберите занятия для погашения",
    en: "Select sessions to repay",
};
