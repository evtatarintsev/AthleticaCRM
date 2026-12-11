//! Перечисления `core`, которые схемы спеки используют напрямую (привязки `typespec/bindings/kotlin.tsp`).
//!
//! В JSON — имя варианта как в Kotlin (`IN_PROGRESS`), у [`OrgBalanceOperationType`] — значение enum БД.

use serde::{Deserialize, Serialize};

/// Объявляет перечисление, которое в JSON пишется именем варианта в `SCREAMING_SNAKE_CASE`.
macro_rules! api_enum {
    ($(
        $(#[$doc:meta])*
        $name:ident { $($(#[$vdoc:meta])* $variant:ident,)+ }
    )+) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum $name {
            $($(#[$vdoc])* $variant,)+
        }
    )+};
}

api_enum! {
    /// День недели в расписании группы; в БД — enum `day_of_week`.
    #[derive(sqlx::Type)]
    #[sqlx(type_name = "day_of_week", rename_all = "SCREAMING_SNAKE_CASE")]
    DayOfWeek {
        /// Понедельник.
        Monday,
        /// Вторник.
        Tuesday,
        /// Среда.
        Wednesday,
        /// Четверг.
        Thursday,
        /// Пятница.
        Friday,
        /// Суббота.
        Saturday,
        /// Воскресенье.
        Sunday,
    }

    /// Пол клиента; в БД — enum `gender`.
    #[derive(sqlx::Type)]
    #[sqlx(type_name = "gender", rename_all = "SCREAMING_SNAKE_CASE")]
    Gender {
        /// Мужской.
        Male,
        /// Женский.
        Female,
    }

    /// Режим активации выданного абонемента; задаётся при выдаче.
    ActivationMode {
        /// Сразу при выдаче; дата начала — дата выдачи.
        Immediate,
        /// С указанной даты; она же дата начала.
        OnDate,
        /// При первом посещении; дата начала — дата этого занятия.
        OnFirstVisit,
    }

    /// Режим закрытия выданного абонемента; задаётся при выдаче.
    CloseMode {
        /// Закрывает сотрудник или бизнес-процесс.
        Manual,
        /// Автоматически, когда списание делает остаток равным 0.
        OnLastSession,
    }

    /// Причина активации абонемента.
    ActivationReason {
        /// При выдаче (режим «сразу» или «с даты» с наступившей датой).
        OnIssue,
        /// Фоном по наступлении даты активации.
        OnDate,
        /// Фоном по наступлении крайней даты активации.
        OnDeadline,
        /// Первым посещением.
        FirstVisit,
    }

    /// Причина закрытия абонемента.
    CloseReason {
        /// Закрыт сотрудником.
        Manual,
        /// Закрыт списанием последнего занятия.
        LastSession,
        /// Историческое основание закрытия по сроку до появления бизнес-процессов.
        Expiry,
        /// Закрыт шагом бизнес-процесса.
        BusinessProcess,
    }

    /// Единица измерения срока действия абонемента или тарифа.
    DurationUnit {
        /// Дни.
        Days,
        /// Месяцы.
        Months,
    }

    /// Положение даты относительно срока активного абонемента.
    TermPosition {
        /// Дата раньше даты начала.
        NotStarted,
        /// Дата начала ≤ дата ≤ дата окончания.
        InTerm,
        /// Дата позже даты окончания.
        Expired,
    }

    /// Причина признака «заканчивается» у активного абонемента.
    EndingSoonReason {
        /// До даты окончания 7 дней или меньше.
        ByDate,
        /// Остаток ровно одно занятие.
        BySessions,
    }

    /// Состояние текущей заморозки абонемента на дату организации.
    FreezeStatus {
        /// Дата начала заморозки ещё не наступила; абонемент обычный активный.
        Scheduled,
        /// Сегодня в периоде заморозки.
        Active,
    }

    /// Состояние запуска бизнес-процесса.
    BusinessProcessRunState {
        /// Запуск в очереди; время следующей попытки может быть в будущем.
        Ready,
        /// Текущий шаг ждёт исхода отправки письма.
        WaitingEmail,
        /// Текущий шаг окончательно отказал.
        Failed,
        /// Узел завершения успешно выполнен.
        Succeeded,
    }

    /// Состояние посещённого шага бизнес-процесса.
    BusinessProcessStepState {
        /// Шаг начат или ожидает технического повтора.
        Pending,
        /// Письмо поставлено в очередь и ждёт исхода отправки.
        WaitingEmail,
        /// Шаг окончательно отказал.
        Failed,
        /// Шаг успешно выполнен.
        Succeeded,
    }

    /// Основание снятия заморозки абонемента.
    UnfreezeReason {
        /// Сотрудник отменил заморозку до её начала.
        Cancelled,
        /// Сотрудник разморозил абонемент досрочно.
        Manual,
        /// Посещение в период заморозки.
        Visit,
        /// Период заморозки закончился.
        Expired,
    }

    /// Применимость метки посещаемости к состоянию отметки; в БД — enum `attendance_label_scope`.
    #[derive(sqlx::Type)]
    #[sqlx(type_name = "attendance_label_scope", rename_all = "lowercase")]
    AttendanceLabelScope {
        /// Метка уточняет присутствие (опоздал, ушёл раньше).
        Present,
        /// Метка уточняет отсутствие (болеет, прогул).
        Absent,
        /// Метка применима к обоим состояниям.
        Any,
    }

    /// Присутствие участника на занятии; отсутствие отметки выражается отсутствием значения. В БД — enum
    /// `attendance_presence`.
    #[derive(sqlx::Type)]
    #[sqlx(type_name = "attendance_presence", rename_all = "lowercase")]
    AttendancePresence {
        /// Участник пришёл.
        Present,
        /// Участник не пришёл.
        Absent,
    }

    /// Вид участия клиента в занятии; в БД — enum `attendance_kind`.
    #[derive(sqlx::Type)]
    #[sqlx(type_name = "attendance_kind", rename_all = "snake_case")]
    ParticipationKind {
        /// Постоянный участник: запись в группу активна на дату занятия.
        Regular,
        /// Разовый участник, добавленный сотрудником на конкретное занятие.
        OneTime,
    }

    /// Вид места хранения денег.
    CashAccountKind {
        /// Наличная касса.
        Cash,
        /// Банковский счёт.
        Bank,
        /// Эквайринг.
        Acquiring,
        /// Онлайн-оплата.
        Online,
    }

    /// Направление статьи ДДС.
    CashDirection {
        /// Поступление.
        Income,
        /// Выбытие.
        Expense,
    }

    /// Вид денежного события главной книги.
    LedgerKind {
        /// Продажа.
        Sale,
        /// Возврат продажи.
        SaleReturn,
        /// Оплата клиента.
        Payment,
        /// Выплата клиенту.
        Payout,
        /// Корректировка.
        Adjustment,
        /// Прочий доход.
        Income,
        /// Расход.
        Expense,
        /// Перемещение между кассами.
        Transfer,
        /// Начальный остаток.
        Opening,
        /// Сторно.
        Reversal,
    }

    /// Вид позиции продажи.
    SaleItemKind {
        /// Абонемент.
        Membership,
        /// Услуга.
        Service,
    }

    /// Состояние оплаты продажи.
    SalePaymentState {
        /// Не оплачена.
        Unpaid,
        /// Оплачена частично.
        Partial,
        /// Оплачена полностью.
        Paid,
    }

    /// Статус доступа к кабинету клиента по паре «клиент — номер телефона».
    ClientAppAccessStatus {
        /// Номер записан у клиента, но не приглашён: доступа нет.
        NotInvited,
        /// Номер приглашён, владелец ещё не подключился.
        Invited,
        /// Владелец номера подключился и видит данные клиента.
        Connected,
        /// Владелец номера сообщил, что приглашение не для него.
        NotMe,
        /// Доступ отключён сотрудником, удалением номера или удалением аккаунта.
        Disabled,
    }

    /// Тип контакта клиента: чем является значение контакта.
    ContactType {
        /// Номер телефона.
        Phone,
        /// Адрес электронной почты.
        Email,
        /// Имя пользователя в Telegram.
        Telegram,
        /// Профиль во ВКонтакте.
        Vk,
        /// Профиль в Facebook.
        Facebook,
    }

    /// Статус занятия; в БД — enum `session_status`.
    #[derive(sqlx::Type)]
    #[sqlx(type_name = "session_status", rename_all = "lowercase")]
    SessionStatus {
        /// Занятие запланировано и ещё не проведено.
        Scheduled,
        /// Занятие проведено.
        Completed,
        /// Занятие отменено.
        Cancelled,
    }

    /// Статус задачи.
    TaskStatus {
        /// Задача создана, ещё не взята в работу.
        Pending,
        /// Задача выполняется.
        InProgress,
        /// Выполнение приостановлено.
        Paused,
        /// Задача завершена.
        Completed,
    }
}

impl AttendanceLabelScope {
    /// Применима ли метка к присутствию [presence].
    pub fn applies_to(self, presence: AttendancePresence) -> bool {
        match self {
            Self::Any => true,
            Self::Present => presence == AttendancePresence::Present,
            Self::Absent => presence == AttendancePresence::Absent,
        }
    }
}

impl DurationUnit {
    /// Значение колонки `duration_unit` — имя константы Kotlin (`DAYS`, `MONTHS`).
    pub fn code(self) -> &'static str {
        match self {
            Self::Days => "DAYS",
            Self::Months => "MONTHS",
        }
    }

    /// Единица срока по значению колонки [code]; неизвестное — ошибка сервера, как `DurationUnit.valueOf`.
    pub fn from_code(code: &str) -> Result<Self, crate::errors::AppError> {
        [Self::Days, Self::Months]
            .into_iter()
            .find(|unit| unit.code() == code)
            .ok_or_else(|| {
                crate::errors::AppError::Internal(anyhow::anyhow!(
                    "Неизвестная единица срока {code}"
                ))
            })
    }
}

/// Значение колонки БД перечисления, которое Kotlin хранит именем константы (`valueOf`/`name`): совпадает с
/// именем варианта в JSON (`ON_FIRST_VISIT`).
pub fn db_code<T: Serialize>(value: T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(code)) => code,
        other => unreachable!("перечисление пишется в JSON строкой: {other:?}"),
    }
}

/// Вариант перечисления по значению колонки [code]; неизвестное — ошибка сервера, как `valueOf`.
pub fn from_db_code<T: serde::de::DeserializeOwned>(
    code: &str,
) -> Result<T, crate::errors::AppError> {
    serde_json::from_value(serde_json::Value::String(code.to_owned())).map_err(|_| {
        crate::errors::AppError::Internal(anyhow::anyhow!(
            "Неизвестное значение перечисления {code}"
        ))
    })
}

/// Тип операции по балансу организации; в JSON — значение enum `org_balance_operation_type` в БД.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgBalanceOperationType {
    /// Пополнение через платёжную систему.
    Replenishment,
    /// Начисление бонусов.
    Bonus,
    /// Списание за использование системы.
    SystemFee,
    /// Административное пополнение.
    AdminCredit,
    /// Административное списание.
    AdminDebit,
    /// Списание за подтверждение входа в кабинет клиента.
    LoginVerification,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_unit_codes_match_json() {
        for unit in [DurationUnit::Days, DurationUnit::Months] {
            assert_eq!(
                serde_json::to_string(&unit).unwrap(),
                format!("\"{}\"", unit.code())
            );
            assert_eq!(DurationUnit::from_code(unit.code()).unwrap(), unit);
        }
        assert!(DurationUnit::from_code("days").is_err());
    }

    #[test]
    fn json_names_match_kotlin() {
        assert_eq!(
            serde_json::to_string(&TaskStatus::InProgress).unwrap(),
            r#""IN_PROGRESS""#
        );
        assert_eq!(
            serde_json::to_string(&ClientAppAccessStatus::NotMe).unwrap(),
            r#""NOT_ME""#
        );
        assert_eq!(
            serde_json::to_string(&LedgerKind::SaleReturn).unwrap(),
            r#""SALE_RETURN""#
        );
        assert_eq!(
            serde_json::to_string(&DayOfWeek::Monday).unwrap(),
            r#""MONDAY""#
        );
        assert_eq!(
            serde_json::to_string(&OrgBalanceOperationType::LoginVerification).unwrap(),
            r#""login_verification""#
        );
        assert_eq!(
            serde_json::from_str::<ContactType>(r#""VK""#).unwrap(),
            ContactType::Vk
        );
        assert!(serde_json::from_str::<Gender>(r#""male""#).is_err());
    }

    #[test]
    fn label_scope_applies_to_presence() {
        assert!(AttendanceLabelScope::Any.applies_to(AttendancePresence::Absent));
        assert!(AttendanceLabelScope::Present.applies_to(AttendancePresence::Present));
        assert!(!AttendanceLabelScope::Present.applies_to(AttendancePresence::Absent));
        assert!(AttendanceLabelScope::Absent.applies_to(AttendancePresence::Absent));
    }
}
