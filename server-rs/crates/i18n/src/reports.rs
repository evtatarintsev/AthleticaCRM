//! Тексты раздела «Отчёты»: отказ в доступе и заголовки выгрузки таблицы показателей (`ReportsRoutes.kt`).

use crate::Text;

/// `ReportsAccessDenied` — нет права `CAN_VIEW_REPORTS` или филиал недоступен.
pub const REPORTS_ACCESS_DENIED: Text = Text {
    ru: "Недостаточно прав для просмотра отчётов",
    en: "You do not have permission to view reports",
};

/// Заголовки колонок выгрузки (`ReportsColumn`): показатель, период, прошлый период, изменение.
pub const REPORTS_COLUMNS: [Text; 4] = [
    Text {
        ru: "Показатель",
        en: "Metric",
    },
    Text {
        ru: "Период",
        en: "Period",
    },
    Text {
        ru: "Прошлый период",
        en: "Previous period",
    },
    Text {
        ru: "Изменение",
        en: "Change",
    },
];
