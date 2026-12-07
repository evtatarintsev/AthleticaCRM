//! Виджеты расписания филиала — аналог `domain/widgets` (`ScheduleWidgets`, `DbScheduleWidget(s)`,
//! `AuditScheduleWidgets`, `WidgetKeys`).
//!
//! Виджет — сущность со своими настройками показа ([`WidgetSettings`]) и публичным ключом ссылки. Все команды
//! требуют права `CAN_MANAGE_WIDGETS`; аудит пишет сам агрегат в транзакции команды, публичный ключ в журнал
//! не попадает.

use std::collections::HashSet;

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, GroupId, ScheduleWidgetId};
use athletica_core::permissions::UserPermission;
use athletica_core::values::{NonBlankName, WidgetHorizon};
use base64ct::{Base64UrlUnpadded, Encoding};
use i18n::clients::GROUP_NOT_FOUND;
use i18n::groups::{WIDGET_NOT_FOUND, WIDGETS_ACCESS_DENIED};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit::{self, AuditAction};

/// Тип сущности виджета в журнале аудита.
const AUDIT_ENTITY: &str = "schedule_widget";

/// Настройки показа виджета; [`Default`] — настройки нового виджета.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetSettings {
    /// Открывается ли публичная страница виджета.
    pub enabled: bool,
    /// На сколько дней вперёд от сегодня видны занятия.
    pub horizon: WidgetHorizon,
    /// Показывать тренеров занятия.
    pub show_coaches: bool,
    /// Показывать зал занятия.
    pub show_hall: bool,
    /// Показывать дисциплины группы.
    pub show_disciplines: bool,
    /// Группы филиала, занятия которых виджет не показывает.
    pub excluded_groups: Vec<GroupId>,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            horizon: WidgetHorizon::DEFAULT,
            show_coaches: false,
            show_hall: true,
            show_disciplines: true,
            excluded_groups: Vec::new(),
        }
    }
}

/// Виджет расписания филиала: публичная страница с занятиями для сайта клуба и ВКонтакте.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleWidget {
    /// Идентификатор виджета.
    id: ScheduleWidgetId,
    /// Филиал, занятия которого показывает виджет.
    branch_id: BranchId,
    /// Название виджета для списка в настройках.
    name: String,
    /// Публичный ключ из ссылки на страницу виджета.
    public_key: String,
    /// Настройки показа.
    settings: WidgetSettings,
    /// Виджет ещё не сохранён: [`ScheduleWidget::save`] пишет в журнал создание, а не изменение.
    is_new: bool,
}

impl ScheduleWidget {
    /// Новый, ещё не сохранённый виджет [id] текущего филиала [ctx] со случайным публичным ключом
    /// (`ScheduleWidgets.new`); запись — [`ScheduleWidget::save`].
    pub fn new(
        ctx: &EmployeeCtx,
        id: ScheduleWidgetId,
        name: NonBlankName,
        settings: WidgetSettings,
    ) -> Self {
        Self {
            id,
            branch_id: ctx.branch_id,
            name: name.into(),
            public_key: new_key(),
            settings,
            is_new: true,
        }
    }

    /// Идентификатор виджета.
    pub fn id(&self) -> ScheduleWidgetId {
        self.id
    }

    /// Филиал виджета.
    pub fn branch_id(&self) -> BranchId {
        self.branch_id
    }

    /// Название виджета.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Публичный ключ ссылки на страницу виджета.
    pub fn public_key(&self) -> &str {
        &self.public_key
    }

    /// Настройки показа.
    pub fn settings(&self) -> &WidgetSettings {
        &self.settings
    }

    /// Копия с названием [name] и настройками [settings], без записи в БД (`withNew`).
    pub fn with(self, name: NonBlankName, settings: WidgetSettings) -> Self {
        Self {
            name: name.into(),
            settings,
            ..self
        }
    }

    /// Сохраняет виджет: INSERT нового либо UPDATE существующего, ключ при изменении не меняется. Исключённая
    /// группа не из филиала виджета — `GROUP_NOT_FOUND`; виджет с этим идентификатором в другом филиале или
    /// организации — `WIDGET_NOT_FOUND`. Пишет снимок в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        require_manage_widgets(ctx)?;
        let excluded = distinct(&self.settings.excluded_groups);
        self.require_branch_groups(ctx, tx, &excluded).await?;
        let saved = sqlx::query(
            "INSERT INTO schedule_widgets (id, org_id, branch_id, name, public_key, enabled, horizon_days,
                                           show_coaches, show_hall, show_disciplines)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (id) DO UPDATE SET
                 name = EXCLUDED.name, enabled = EXCLUDED.enabled, horizon_days = EXCLUDED.horizon_days,
                 show_coaches = EXCLUDED.show_coaches, show_hall = EXCLUDED.show_hall,
                 show_disciplines = EXCLUDED.show_disciplines
             WHERE schedule_widgets.org_id = $2 AND schedule_widgets.branch_id = $3",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(self.branch_id)
        .bind(&self.name)
        .bind(&self.public_key)
        .bind(self.settings.enabled)
        .bind(self.settings.horizon.days())
        .bind(self.settings.show_coaches)
        .bind(self.settings.show_hall)
        .bind(self.settings.show_disciplines)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        athletica_core::ensure!(
            saved > 0,
            "WIDGET_NOT_FOUND",
            WIDGET_NOT_FOUND.get(ctx.lang)
        );
        sqlx::query("DELETE FROM schedule_widget_excluded_groups WHERE widget_id = $1")
            .bind(self.id)
            .execute(&mut *tx)
            .await?;
        if !excluded.is_empty() {
            sqlx::query(
                "INSERT INTO schedule_widget_excluded_groups (widget_id, group_id)
                 SELECT $1, g FROM unnest($2::uuid[]) AS g",
            )
            .bind(self.id)
            .bind(&excluded)
            .execute(&mut *tx)
            .await?;
        }
        let action = if self.is_new {
            AuditAction::Create
        } else {
            AuditAction::Update
        };
        audit::log(
            ctx,
            tx,
            action,
            AUDIT_ENTITY,
            self.id,
            Some(self.snapshot()),
        )
        .await
    }

    /// Заменяет публичный ключ новым случайным; старая ссылка перестаёт открывать виджет.
    pub async fn regenerate_key(
        &mut self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
    ) -> Result<(), AppError> {
        require_manage_widgets(ctx)?;
        let key = new_key();
        sqlx::query(
            "UPDATE schedule_widgets SET public_key = $1 WHERE id = $2 AND org_id = $3 AND branch_id = $4",
        )
        .bind(&key)
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(self.branch_id)
        .execute(&mut *tx)
        .await?;
        self.public_key = key;
        let data = json!({ "keyRegenerated": true });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            AUDIT_ENTITY,
            self.id,
            Some(data),
        )
        .await
    }

    /// Удаляет виджет вместе со списком исключённых групп и пишет снимок в журнал аудита.
    pub async fn delete(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        require_manage_widgets(ctx)?;
        sqlx::query(
            "DELETE FROM schedule_widgets WHERE id = $1 AND org_id = $2 AND branch_id = $3",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(self.branch_id)
        .execute(&mut *tx)
        .await?;
        audit::log(
            ctx,
            tx,
            AuditAction::Delete,
            AUDIT_ENTITY,
            self.id,
            Some(self.snapshot()),
        )
        .await
    }

    /// Проверяет, что все исключённые группы [excluded] — группы филиала виджета; иначе `GROUP_NOT_FOUND`.
    async fn require_branch_groups(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        excluded: &[Uuid],
    ) -> Result<(), AppError> {
        if excluded.is_empty() {
            return Ok(());
        }
        let found: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM groups WHERE id = ANY($1) AND org_id = $2 AND branch_id = $3",
        )
        .bind(excluded)
        .bind(ctx.org_id)
        .bind(self.branch_id)
        .fetch_one(tx)
        .await?;
        athletica_core::ensure!(
            usize::try_from(found).is_ok_and(|found| found == excluded.len()),
            "GROUP_NOT_FOUND",
            GROUP_NOT_FOUND.get(ctx.lang)
        );
        Ok(())
    }

    /// Снимок для журнала аудита с ключами `ScheduleWidgetAuditData`; публичного ключа в нём нет.
    fn snapshot(&self) -> Value {
        json!({
            "name": self.name,
            "enabled": self.settings.enabled,
            "horizonDays": self.settings.horizon.days(),
            "showCoaches": self.settings.show_coaches,
            "showHall": self.settings.show_hall,
            "showDisciplines": self.settings.show_disciplines,
            "excludedGroups": self.settings.excluded_groups,
        })
    }
}

/// Виджет [id] текущего филиала [ctx]; `WIDGET_NOT_FOUND`, если его нет. Исключённые группы — по идентификатору.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ScheduleWidgetId,
) -> Result<ScheduleWidget, AppError> {
    let row: Option<(String, String, bool, i32, bool, bool, bool)> = sqlx::query_as(
        "SELECT name, public_key, enabled, horizon_days, show_coaches, show_hall, show_disciplines
         FROM schedule_widgets
         WHERE id = $1 AND org_id = $2 AND branch_id = $3",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (name, public_key, enabled, horizon_days, show_coaches, show_hall, show_disciplines) =
        athletica_core::ensure_some!(row, "WIDGET_NOT_FOUND", WIDGET_NOT_FOUND.get(ctx.lang));
    let excluded_groups = sqlx::query_scalar(
        "SELECT group_id FROM schedule_widget_excluded_groups WHERE widget_id = $1 ORDER BY group_id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let horizon = WidgetHorizon::try_from(horizon_days)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("горизонт виджета {id} в БД: {err}")))?;
    Ok(ScheduleWidget {
        id,
        branch_id: ctx.branch_id,
        name,
        public_key,
        settings: WidgetSettings {
            enabled,
            horizon,
            show_coaches,
            show_hall,
            show_disciplines,
            excluded_groups,
        },
        is_new: false,
    })
}

/// Право на виджеты (`requireManageWidgets`): без `CAN_MANAGE_WIDGETS` — `PERMISSION_DENIED`.
fn require_manage_widgets(ctx: &EmployeeCtx) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageWidgets),
        "PERMISSION_DENIED",
        WIDGETS_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Новый публичный ключ виджета (`newWidgetKey`): 32 байта криптостойкого генератора ОС в base64url без
/// выравнивания — 43 символа.
fn new_key() -> String {
    use argon2::password_hash::rand_core::{OsRng, RngCore};
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    Base64UrlUnpadded::encode_string(&bytes)
}

/// Группы [ids] без повторов, в порядке первого появления (`distinct()`); за линейное время — список приходит
/// из тела запроса и может быть длинным.
fn distinct(ids: &[GroupId]) -> Vec<Uuid> {
    let mut seen = HashSet::with_capacity(ids.len());
    ids.iter()
        .map(|id| id.0)
        .filter(|id| seen.insert(*id))
        .collect()
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::EmployeePermissions;
    use athletica_core::testing::TestDb;

    use super::*;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    /// Организация с филиалом контекста и сотрудником с правом на виджеты.
    async fn manager(db: &TestDb) -> EmployeeCtx {
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.permissions = EmployeePermissions {
            granted: HashSet::from([UserPermission::CanManageWidgets]),
            ..EmployeePermissions::default()
        };
        branch(db, &ctx, ctx.branch_id).await;
        ctx
    }

    async fn branch(db: &TestDb, ctx: &EmployeeCtx, id: BranchId) {
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(ctx.org_id)
            .bind(id.to_string())
            .execute(&db.pool)
            .await
            .unwrap();
    }

    async fn group(db: &TestDb, ctx: &EmployeeCtx, branch_id: BranchId) -> GroupId {
        let id = GroupId::generate();
        sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
            .bind(id)
            .bind(ctx.org_id)
            .bind(branch_id)
            .bind(id.to_string())
            .execute(&db.pool)
            .await
            .unwrap();
        id
    }

    async fn audit_actions(db: &TestDb, id: ScheduleWidgetId) -> Vec<(String, Option<Value>)> {
        sqlx::query_as::<_, (String, Option<sqlx::types::Json<Value>>)>(
            "SELECT action_type, data FROM audit_logs
             WHERE entity_type = 'schedule_widget' AND entity_id = $1 ORDER BY created_at, id",
        )
        .bind(id)
        .fetch_all(&db.pool)
        .await
        .unwrap()
        .into_iter()
        .map(|(action, data)| (action, data.map(|data| data.0)))
        .collect()
    }

    #[tokio::test]
    async fn new_widget_gets_defaults_and_random_key() {
        let db = TestDb::new().await.unwrap();
        let ctx = manager(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        let id = ScheduleWidgetId::generate();
        let widget = ScheduleWidget::new(&ctx, id, name("Сайт"), WidgetSettings::default());
        widget.save(&ctx, &mut tx).await.unwrap();
        let other = ScheduleWidget::new(
            &ctx,
            ScheduleWidgetId::generate(),
            name("ВК"),
            WidgetSettings::default(),
        );

        let loaded = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(loaded.name(), "Сайт");
        assert_eq!(loaded.settings(), &WidgetSettings::default());
        assert_eq!(loaded.public_key(), widget.public_key());
        assert_eq!(widget.public_key().len(), 43);
        assert!(
            widget
                .public_key()
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(widget.public_key(), other.public_key());
    }

    #[tokio::test]
    async fn settings_and_branch_groups_are_saved_foreign_group_is_refused() {
        let db = TestDb::new().await.unwrap();
        let ctx = manager(&db).await;
        let adults = group(&db, &ctx, ctx.branch_id).await;
        let kids = group(&db, &ctx, ctx.branch_id).await;
        let north = BranchId::generate();
        branch(&db, &ctx, north).await;
        let northern = group(&db, &ctx, north).await;
        let id = ScheduleWidgetId::generate();
        let settings = WidgetSettings {
            enabled: false,
            horizon: WidgetHorizon::try_from(7).unwrap(),
            show_coaches: true,
            show_hall: false,
            show_disciplines: false,
            excluded_groups: vec![kids, adults, kids],
        };
        let mut tx = db.pool.begin().await.unwrap();
        ScheduleWidget::new(&ctx, id, name("Сайт"), settings.clone())
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let mut tx = db.pool.begin().await.unwrap();
        let loaded = by_id(&ctx, &mut tx, id).await.unwrap();
        let mut expected = vec![adults, kids];
        expected.sort_by_key(|id| id.0);
        assert_eq!(loaded.settings().excluded_groups, expected);
        assert_eq!(
            loaded.settings(),
            &WidgetSettings {
                excluded_groups: expected.clone(),
                ..settings
            }
        );

        let error = loaded
            .with(
                name("Другое"),
                WidgetSettings {
                    excluded_groups: vec![northern],
                    ..WidgetSettings::default()
                },
            )
            .save(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "GROUP_NOT_FOUND");
        drop(tx);
        let mut tx = db.pool.begin().await.unwrap();
        let unchanged = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(unchanged.name(), "Сайт");
        assert_eq!(unchanged.settings().excluded_groups, expected);
    }

    #[tokio::test]
    async fn foreign_widget_is_neither_found_nor_overwritten() {
        let db = TestDb::new().await.unwrap();
        let ctx = manager(&db).await;
        let stranger = manager(&db).await;
        let other_branch = EmployeeCtx {
            branch_id: BranchId::generate(),
            ..ctx.clone()
        };
        branch(&db, &ctx, other_branch.branch_id).await;
        let id = ScheduleWidgetId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        ScheduleWidget::new(&ctx, id, name("Сайт"), WidgetSettings::default())
            .save(&ctx, &mut tx)
            .await
            .unwrap();

        for other in [&stranger, &other_branch] {
            let error = by_id(other, &mut tx, id).await.unwrap_err();
            assert_eq!(error.code(), "WIDGET_NOT_FOUND");
            let error = ScheduleWidget::new(other, id, name("Чужой"), WidgetSettings::default())
                .save(other, &mut tx)
                .await
                .unwrap_err();
            assert_eq!(error.code(), "WIDGET_NOT_FOUND");
        }
        assert_eq!(by_id(&ctx, &mut tx, id).await.unwrap().name(), "Сайт");
    }

    #[tokio::test]
    async fn regenerate_and_delete_are_audited_without_key() {
        let db = TestDb::new().await.unwrap();
        let ctx = manager(&db).await;
        let excluded = group(&db, &ctx, ctx.branch_id).await;
        let id = ScheduleWidgetId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        let settings = WidgetSettings {
            excluded_groups: vec![excluded],
            ..WidgetSettings::default()
        };
        ScheduleWidget::new(&ctx, id, name("Сайт"), settings)
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        let mut widget = by_id(&ctx, &mut tx, id).await.unwrap();
        let old = widget.public_key().to_owned();
        widget.regenerate_key(&ctx, &mut tx).await.unwrap();
        assert_ne!(widget.public_key(), old);
        let widget = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_ne!(widget.public_key(), old);
        widget
            .clone()
            .with(name("Сайт клуба"), widget.settings().clone())
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .delete(&ctx, &mut tx)
            .await
            .unwrap();
        assert_eq!(
            by_id(&ctx, &mut tx, id).await.unwrap_err().code(),
            "WIDGET_NOT_FOUND"
        );
        tx.commit().await.unwrap();

        let snapshot = |name: &str| {
            json!({
                "name": name, "enabled": true, "horizonDays": 30, "showCoaches": false, "showHall": true,
                "showDisciplines": true, "excludedGroups": [excluded.to_string()],
            })
        };
        assert_eq!(
            audit_actions(&db, id).await,
            vec![
                ("create".to_owned(), Some(snapshot("Сайт"))),
                ("update".to_owned(), Some(json!({ "keyRegenerated": true }))),
                ("update".to_owned(), Some(snapshot("Сайт клуба"))),
                ("delete".to_owned(), Some(snapshot("Сайт клуба"))),
            ]
        );
        let excluded_left: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM schedule_widget_excluded_groups WHERE widget_id = $1",
        )
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(excluded_left, 0);
    }

    #[tokio::test]
    async fn commands_need_manage_widgets_permission() {
        let db = TestDb::new().await.unwrap();
        let ctx = manager(&db).await;
        let clerk = EmployeeCtx {
            employee: athletica_core::auth::EmployeeActor {
                permissions: EmployeePermissions::default(),
                ..ctx.employee.clone()
            },
            ..ctx.clone()
        };
        let id = ScheduleWidgetId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        let error = ScheduleWidget::new(&clerk, id, name("Сайт"), WidgetSettings::default())
            .save(&clerk, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        assert_eq!(
            error.to_string(),
            "PERMISSION_DENIED: Недостаточно прав для управления виджетами"
        );
        ScheduleWidget::new(&ctx, id, name("Сайт"), WidgetSettings::default())
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        let mut widget = by_id(&clerk, &mut tx, id).await.unwrap();
        let key = widget.public_key().to_owned();
        assert_eq!(
            widget
                .regenerate_key(&clerk, &mut tx)
                .await
                .unwrap_err()
                .code(),
            "PERMISSION_DENIED"
        );
        assert_eq!(
            widget.delete(&clerk, &mut tx).await.unwrap_err().code(),
            "PERMISSION_DENIED"
        );
        assert_eq!(by_id(&ctx, &mut tx, id).await.unwrap().public_key(), key);
    }
}
