//! Настройки организации — аналог `domain/org` (`Organizations`), `domain/attendancecontrol`,
//! `domain/clientcard`, `domain/medicalcertificates` (`MedicalCertificateSettings`) и
//! `MedicalCertificateActions.updateSettings`. Права не проверяются: настройки меняет любой сотрудник, как в Kotlin.

use athletica_core::auth::{Actor, EmployeeCtx, SystemCtx};
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::OrgId;
use athletica_core::money::Currency;
use athletica_core::values::{NonBlankName, TimeZoneId, kotlin_trim};
use i18n::org::{ORG_NOT_FOUND, medical_certificates_has_open_tasks};
use sqlx::PgConnection;

/// Организация: название, часовой пояс и валюта (задаётся при регистрации и не меняется).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organization {
    /// Название.
    name: String,
    /// Часовой пояс IANA.
    timezone: String,
    /// Валюта всех денежных операций.
    currency: Currency,
}

impl Organization {
    /// Название.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Часовой пояс IANA.
    pub fn timezone(&self) -> &str {
        &self.timezone
    }

    /// Валюта организации.
    pub fn currency(&self) -> Currency {
        self.currency
    }

    /// Копия с названием [name] и поясом [timezone], без записи в БД.
    pub fn with_new(self, name: NonBlankName, timezone: TimeZoneId) -> Self {
        Self {
            name: name.into(),
            timezone: timezone.as_str().to_owned(),
            ..self
        }
    }

    /// Сохраняет название и пояс организации [ctx]; пояс, отвергнутый базой, — `INVALID_TIMEZONE`.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query("UPDATE organizations SET name = $2, timezone = $3 WHERE id = $1")
            .bind(ctx.org_id)
            .bind(&self.name)
            .bind(&self.timezone)
            .execute(tx)
            .await
            .on_violation("ck_organizations_timezone", || {
                AppError::domain("INVALID_TIMEZONE", "Неизвестный часовой пояс")
            })?;
        Ok(())
    }
}

/// Организация запроса [ctx]; `ORG_NOT_FOUND`, если её нет.
pub async fn current(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<Organization, AppError> {
    let row: Option<(String, String, String)> =
        sqlx::query_as("SELECT name, timezone, currency FROM organizations WHERE id = $1")
            .bind(ctx.org_id)
            .fetch_optional(tx)
            .await?;
    let (name, timezone, currency) =
        athletica_core::ensure_some!(row, "ORG_NOT_FOUND", ORG_NOT_FOUND.get(ctx.lang));
    Ok(Organization {
        name,
        timezone,
        currency: Currency::from_code(kotlin_trim(&currency))?,
    })
}

/// «Сегодня» организации [ctx] — дата момента [now] в её часовом поясе (`OrgCalendar.today`);
/// `ORG_NOT_FOUND`, если её нет.
pub async fn today(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    now: jiff::Timestamp,
) -> Result<jiff::civil::Date, AppError> {
    today_of(Actor::Employee(ctx), tx, now).await
}

/// «Сегодня» организации [actor] — сотрудника или фоновой операции — на момент [now]; см. [`today`].
pub async fn today_of(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    now: jiff::Timestamp,
) -> Result<jiff::civil::Date, AppError> {
    let today: Option<jiff_sqlx::Date> = sqlx::query_scalar(
        "SELECT ($1 AT TIME ZONE timezone)::date FROM organizations WHERE id = $2",
    )
    .bind(jiff_sqlx::ToSqlx::to_sqlx(now))
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?;
    let today =
        athletica_core::ensure_some!(today, "ORG_NOT_FOUND", ORG_NOT_FOUND.get(actor.lang()));
    Ok(today.to_jiff())
}

/// Служебный контекст организации [org_id] с её валютой (`SystemContexts.forOrg`); `ORG_NOT_FOUND`, если её нет.
pub async fn system_ctx(tx: &mut PgConnection, org_id: OrgId) -> Result<SystemCtx, AppError> {
    let currency: Option<String> =
        sqlx::query_scalar("SELECT currency FROM organizations WHERE id = $1")
            .bind(org_id)
            .fetch_optional(tx)
            .await?;
    let currency = athletica_core::ensure_some!(
        currency,
        "ORG_NOT_FOUND",
        format!("Organization {org_id} not found")
    );
    Ok(SystemCtx {
        org_id,
        currency: Currency::from_code(kotlin_trim(&currency))?,
    })
}

/// Окно закрытия журнала: минуты после окончания занятия до задачи «Закрыть журнал», от
/// [`JournalCloseDelay::MIN_MINUTES`] до [`JournalCloseDelay::MAX_MINUTES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalCloseDelay(i32);

impl JournalCloseDelay {
    /// Минимальное окно — 15 минут.
    pub const MIN_MINUTES: i32 = 15;
    /// Максимальное окно — неделя.
    pub const MAX_MINUTES: i32 = 7 * 24 * 60;
    /// Окно по умолчанию — 2 часа (`JournalWindowSql.DEFAULT_DELAY_MINUTES`).
    pub const DEFAULT: Self = Self(120);

    /// Окно в [minutes] минут; вне диапазона — `INVALID_JOURNAL_CLOSE_DELAY` (текст только русский, как в Kotlin).
    pub fn parse(minutes: i32) -> Result<Self, AppError> {
        athletica_core::ensure!(
            (Self::MIN_MINUTES..=Self::MAX_MINUTES).contains(&minutes),
            "INVALID_JOURNAL_CLOSE_DELAY",
            format!(
                "Время на закрытие журнала должно быть от {} минут до {} минут",
                Self::MIN_MINUTES,
                Self::MAX_MINUTES
            )
        );
        Ok(Self(minutes))
    }

    /// Длительность окна в минутах.
    pub fn minutes(self) -> i32 {
        self.0
    }
}

/// Контроль посещаемости: создавать ли задачу по незакрытому вовремя журналу и через сколько.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttendanceControl {
    /// Создавать ли задачу «Закрыть журнал».
    pub overdue_task_enabled: bool,
    /// Окно закрытия журнала.
    pub overdue_task_delay: JournalCloseDelay,
}

impl AttendanceControl {
    /// Настройки организации [ctx]; пока их не сохраняли — задача включена, окно 2 часа.
    pub async fn current(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<Self, AppError> {
        let row: Option<(bool, i32)> = sqlx::query_as(
            "SELECT overdue_task_enabled, overdue_task_delay_minutes
             FROM attendance_control_settings WHERE org_id = $1",
        )
        .bind(ctx.org_id)
        .fetch_optional(tx)
        .await?;
        let Some((enabled, minutes)) = row else {
            return Ok(Self {
                overdue_task_enabled: true,
                overdue_task_delay: JournalCloseDelay::DEFAULT,
            });
        };
        let delay = JournalCloseDelay::parse(minutes).map_err(|err| {
            AppError::Internal(anyhow::anyhow!(
                "окно закрытия журнала {minutes} в базе: {err}"
            ))
        })?;
        Ok(Self {
            overdue_task_enabled: enabled,
            overdue_task_delay: delay,
        })
    }

    /// Сохраняет настройки организации [ctx].
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO attendance_control_settings (org_id, overdue_task_enabled, overdue_task_delay_minutes, updated_at)
             VALUES ($1, $2, $3, DEFAULT)
             ON CONFLICT (org_id) DO UPDATE
             SET overdue_task_enabled = EXCLUDED.overdue_task_enabled,
                 overdue_task_delay_minutes = EXCLUDED.overdue_task_delay_minutes,
                 updated_at = EXCLUDED.updated_at",
        )
        .bind(ctx.org_id)
        .bind(self.overdue_task_enabled)
        .bind(self.overdue_task_delay.minutes())
        .execute(tx)
        .await?;
        Ok(())
    }
}

/// Включаемые разделы карточки клиента; выключение не удаляет данные.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, sqlx::FromRow)]
pub struct ClientCardSections {
    /// Задачи.
    pub tasks: bool,
    /// Заметки.
    pub notes: bool,
    /// Переписка.
    pub chat: bool,
    /// Документы.
    pub documents: bool,
}

impl ClientCardSections {
    /// Разделы организации [ctx]; без сохранённых настроек все скрыты.
    pub async fn current(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<Self, AppError> {
        let sections = sqlx::query_as(
            "SELECT tasks, notes, chat, documents FROM client_card_sections WHERE org_id = $1",
        )
        .bind(ctx.org_id)
        .fetch_optional(tx)
        .await?;
        Ok(sections.unwrap_or_default())
    }

    /// Сохраняет разделы организации [ctx].
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO client_card_sections (org_id, tasks, notes, chat, documents)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (org_id) DO UPDATE
             SET tasks = EXCLUDED.tasks, notes = EXCLUDED.notes,
                 chat = EXCLUDED.chat, documents = EXCLUDED.documents",
        )
        .bind(ctx.org_id)
        .bind(self.tasks)
        .bind(self.notes)
        .bind(self.chat)
        .bind(self.documents)
        .execute(tx)
        .await?;
        Ok(())
    }
}

/// Включена ли у организации [ctx] настройка «Медицинские справки»; пока её не сохраняли — выключена.
pub async fn medical_certificates_enabled(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
) -> Result<bool, AppError> {
    medical_certificates_enabled_in(tx, ctx.org_id, false).await
}

/// Настройка справок организации [org_id]; [lock] — заблокировать строку до конца транзакции (`FOR UPDATE`,
/// `lockedEnabled`): выключение настройки и создание задачи на подтверждение не идут одновременно.
pub async fn medical_certificates_enabled_in(
    tx: &mut PgConnection,
    org_id: OrgId,
    lock: bool,
) -> Result<bool, AppError> {
    let lock = if lock { "FOR UPDATE" } else { "" };
    let enabled: Option<bool> = sqlx::query_scalar(&format!(
        "SELECT enabled FROM medical_certificate_settings WHERE org_id = $1 {lock}"
    ))
    .bind(org_id)
    .fetch_optional(tx)
    .await?;
    Ok(enabled.unwrap_or(false))
}

/// Включает или выключает справки организации [ctx]. Строка настройки блокируется до конца транзакции:
/// выключение при открытых задачах на подтверждение справок — `MEDICAL_CERTIFICATES_HAS_OPEN_TASKS` с их числом.
pub async fn update_medical_certificates(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    enable: bool,
) -> Result<(), AppError> {
    if !enable && medical_certificates_enabled_in(tx, ctx.org_id, true).await? {
        let open: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM client_medical_certificates m JOIN tasks t ON t.id = m.pending_task_id
             WHERE m.org_id = $1 AND t.status <> 'COMPLETED'",
        )
        .bind(ctx.org_id)
        .fetch_one(&mut *tx)
        .await?;
        athletica_core::ensure!(
            open == 0,
            "MEDICAL_CERTIFICATES_HAS_OPEN_TASKS",
            medical_certificates_has_open_tasks(ctx.lang, open)
        );
    }
    sqlx::query(
        "INSERT INTO medical_certificate_settings (org_id, enabled, updated_at)
         VALUES ($1, $2, DEFAULT)
         ON CONFLICT (org_id) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = EXCLUDED.updated_at",
    )
    .bind(ctx.org_id)
    .bind(enable)
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    #[tokio::test]
    async fn organization_renames_and_changes_timezone() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let org = current(&ctx, &mut tx).await.unwrap();
        assert_eq!(org.currency(), Currency::Rub);
        org.with_new(
            NonBlankName::try_from(" Спортклуб ".to_owned()).unwrap(),
            TimeZoneId::try_from("Asia/Yekaterinburg".to_owned()).unwrap(),
        )
        .save(&ctx, &mut tx)
        .await
        .unwrap();
        let org = current(&ctx, &mut tx).await.unwrap();
        assert_eq!(
            (org.name(), org.timezone()),
            ("Спортклуб", "Asia/Yekaterinburg")
        );

        let missing = athletica_core::testing::employee_ctx(athletica_core::ids::OrgId::generate());
        assert_eq!(
            current(&missing, &mut tx).await.unwrap_err().code(),
            "ORG_NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn attendance_control_defaults_then_saved_per_org() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let defaults = AttendanceControl::current(&ctx, &mut tx).await.unwrap();
        assert!(defaults.overdue_task_enabled);
        assert_eq!(defaults.overdue_task_delay.minutes(), 120);

        let saved = AttendanceControl {
            overdue_task_enabled: false,
            overdue_task_delay: JournalCloseDelay::parse(15).unwrap(),
        };
        saved.save(&ctx, &mut tx).await.unwrap();
        saved.save(&ctx, &mut tx).await.unwrap();
        assert_eq!(
            AttendanceControl::current(&ctx, &mut tx).await.unwrap(),
            saved
        );
        assert_eq!(
            AttendanceControl::current(&other, &mut tx).await.unwrap(),
            defaults
        );
    }

    #[test]
    fn journal_close_delay_bounds() {
        assert!(JournalCloseDelay::parse(15).is_ok());
        assert!(JournalCloseDelay::parse(10_080).is_ok());
        let error = JournalCloseDelay::parse(14).unwrap_err();
        assert_eq!(error.code(), "INVALID_JOURNAL_CLOSE_DELAY");
        assert_eq!(
            error.to_string(),
            "INVALID_JOURNAL_CLOSE_DELAY: Время на закрытие журнала должно быть от 15 минут до 10080 минут"
        );
        assert!(JournalCloseDelay::parse(10_081).is_err());
    }

    #[tokio::test]
    async fn client_card_sections_hidden_until_saved() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            ClientCardSections::current(&ctx, &mut tx).await.unwrap(),
            ClientCardSections::default()
        );
        let sections = ClientCardSections {
            tasks: true,
            notes: false,
            chat: true,
            documents: true,
        };
        sections.save(&ctx, &mut tx).await.unwrap();
        assert_eq!(
            ClientCardSections::current(&ctx, &mut tx).await.unwrap(),
            sections
        );
    }

    #[tokio::test]
    async fn medical_certificates_cannot_be_disabled_with_open_tasks() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        assert!(!medical_certificates_enabled(&ctx, &mut tx).await.unwrap());
        update_medical_certificates(&ctx, &mut tx, true)
            .await
            .unwrap();
        assert!(medical_certificates_enabled(&ctx, &mut tx).await.unwrap());

        let task_id = uuid::Uuid::now_v7();
        let client_id = uuid::Uuid::now_v7();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Клиент', 'MALE')",
        )
        .bind(client_id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tasks (id, org_id, created_by, title, status) VALUES ($1, $2, $3, 'Справка', 'PENDING')",
        )
        .bind(task_id)
        .bind(ctx.org_id)
        .bind(ctx.employee.id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO client_medical_certificates (client_id, org_id, pending_task_id) VALUES ($1, $2, $3)",
        )
        .bind(client_id)
        .bind(ctx.org_id)
        .bind(task_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        let error = update_medical_certificates(&ctx, &mut tx, false)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "MEDICAL_CERTIFICATES_HAS_OPEN_TASKS");
        assert!(error.to_string().contains("— 1."), "{error}");
    }
}
