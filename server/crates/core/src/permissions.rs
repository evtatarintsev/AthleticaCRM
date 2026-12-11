//! Права сотрудника — аналог `core/permissions/Permission.kt`.

use serde::{Deserialize, Serialize};

/// Право, которое может быть выдано сотруднику организации; в JSON — имя как в Kotlin (`CAN_VIEW_FINANCE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserPermission {
    /// Управление балансом организации.
    CanManageOrgBalance,
    /// Просмотр баланса клиента.
    CanViewClientBalance,
    /// Приём оплат клиентов и отмена своих сегодняшних оплат.
    CanAcceptPayments,
    /// Управление кассами, статьями и финансовыми операциями организации.
    CanManageFinance,
    /// Просмотр кассового журнала, остатков касс и отчёта ДДС.
    CanViewFinance,
    /// Раздел «Отчёты»; денежные отчёты дополнительно требуют `CanViewFinance` или `CanViewClientBalance`.
    CanViewReports,
    /// Задачи всех сотрудников, а не только свои.
    CanViewAllTasks,
    /// Создание и редактирование чужих задач.
    CanManageTasks,
    /// AI-помощник организации.
    CanUseAssistant,
    /// Создание, настройка и удаление виджетов расписания для сайта и ВКонтакте.
    CanManageWidgets,
    /// Включение и выключение кабинета клиента и приглашение в него всех клиентов сразу.
    CanManageClientApp,
    /// Управление бизнес-процессами организации, просмотр истории и повтор запусков.
    CanManageBusinessProcesses,
}

impl UserPermission {
    /// Все права в порядке объявления `UserPermission.entries` Kotlin.
    pub const ALL: [UserPermission; 12] = [
        Self::CanManageOrgBalance,
        Self::CanViewClientBalance,
        Self::CanAcceptPayments,
        Self::CanManageFinance,
        Self::CanViewFinance,
        Self::CanViewReports,
        Self::CanViewAllTasks,
        Self::CanManageTasks,
        Self::CanUseAssistant,
        Self::CanManageWidgets,
        Self::CanManageClientApp,
        Self::CanManageBusinessProcesses,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_names_match_kotlin() {
        assert_eq!(
            serde_json::to_string(&UserPermission::CanManageOrgBalance).unwrap(),
            r#""CAN_MANAGE_ORG_BALANCE""#
        );
        assert_eq!(
            serde_json::from_str::<UserPermission>(r#""CAN_MANAGE_CLIENT_APP""#).unwrap(),
            UserPermission::CanManageClientApp
        );
    }
}
