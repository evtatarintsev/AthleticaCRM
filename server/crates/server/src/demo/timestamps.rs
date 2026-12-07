//! Сдвиг технических времён (`created_at` и подобных) в день истории — `DemoTimestamps.kt`.
//!
//! Доменные операции не принимают время создания: его ставит `DEFAULT now()`, `clock_timestamp()` или часы
//! приложения, то есть момент наполнения. Строки, записанные за текущий день симуляции, ещё датированы не раньше
//! начала транзакции, а строки прошлых дней уже сдвинуты в прошлое, поэтому отбор `>= transaction_timestamp()`
//! по строкам текущей транзакции (`xmin`) точен без учёта идентификаторов. Деловые даты (продажи, оплаты,
//! занятия) задают сами доменные операции и здесь не меняются. Главная книга неизменяема триггером, поэтому её
//! время записи не сдвигается: в ней значима дата операции `occurred_on`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Колонки технических времён в таблицах с `org_id`; по ним и [`CHILD_COLUMNS`] тест проверяет отсутствие
/// момента наполнения.
pub const ORG_COLUMNS: [(&str, &str); 26] = [
    ("branches", "created_at"),
    ("halls", "created_at"),
    ("roles", "created_at"),
    ("employees", "joined_at"),
    ("disciplines", "created_at"),
    ("lead_sources", "created_at"),
    ("custom_field_definitions", "created_at"),
    ("subscription_tariffs", "created_at"),
    ("attendance_labels", "created_at"),
    ("clients", "created_at"),
    ("client_contacts", "created_at"),
    ("client_notes", "created_at"),
    ("groups", "created_at"),
    ("schedule_slots", "created_at"),
    ("sessions", "created_at"),
    ("sessions", "completed_at"),
    ("sessions", "cancelled_at"),
    ("sales", "created_at"),
    ("memberships", "created_at"),
    ("membership_events", "occurred_at"),
    ("tasks", "created_at"),
    ("tasks", "updated_at"),
    ("tasks", "completed_at"),
    ("notifications", "created_at"),
    ("audit_logs", "created_at"),
    ("domain_events", "created_at"),
];

/// Колонки таблиц без `org_id`: таблица, колонка, родительская таблица и ссылка на неё.
pub const CHILD_COLUMNS: [(&str, &str, &str, &str); 4] = [
    ("session_attendance", "created_at", "sessions", "session_id"),
    ("session_attendance", "marked_at", "sessions", "session_id"),
    ("enrollments", "enrolled_at", "groups", "group_id"),
    ("enrollments", "left_at", "groups", "group_id"),
];

/// Строка записана или изменена текущей транзакцией. Без этого условия под READ COMMITTED сдвиг задел бы
/// строки, которые параллельные транзакции закоммитили во время наполнения, и перенёс бы их в историю.
const OWN_ROW: &str = "xmin = pg_current_xact_id()::xid";

/// Полдень дня `$2` в часовом поясе организации `$1`, не позже начала транзакции.
const DAY_TS: &str = "(SELECT LEAST(($2::date + time '12:00') AT TIME ZONE o.timezone, \
     transaction_timestamp() - interval '1 minute') FROM organizations o WHERE o.id = $1)";

/// Сдвигает технические времена строк организации [ctx], записанных за день [day], на полдень этого дня в
/// часовом поясе организации; для сегодняшнего дня — не позже чем за минуту до начала транзакции. Только строки
/// текущей транзакции. Ограничение (`shortcut` Kotlin): для поясов дальше UTC+12 полдень по местному времени
/// даёт в UTC другую дату.
pub(super) async fn shift(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    day: Date,
) -> Result<(), AppError> {
    for (table, column) in ORG_COLUMNS {
        let sql = format!(
            "UPDATE {table} SET {column} = {DAY_TS} \
             WHERE org_id = $1 AND {column} >= transaction_timestamp() AND {OWN_ROW}"
        );
        execute(tx, &sql, ctx, day).await?;
    }
    for (table, column, parent, reference) in CHILD_COLUMNS {
        let sql = format!(
            "UPDATE {table} c SET {column} = {DAY_TS} FROM {parent} p \
             WHERE p.id = c.{reference} AND p.org_id = $1 AND c.{column} >= transaction_timestamp() AND c.{OWN_ROW}"
        );
        execute(tx, &sql, ctx, day).await?;
    }
    Ok(())
}

/// Выполняет сдвиг [sql] с организацией [ctx] и днём [day].
async fn execute(
    tx: &mut PgConnection,
    sql: &str,
    ctx: &EmployeeCtx,
    day: Date,
) -> Result<(), AppError> {
    sqlx::query(sql)
        .bind(ctx.org_id)
        .bind(day.to_sqlx())
        .execute(tx)
        .await?;
    Ok(())
}
