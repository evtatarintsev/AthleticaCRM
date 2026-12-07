//! Справочник меток посещаемости — аналог `AttendanceLabel`, `DbAttendanceLabels`, `AuditAttendanceLabels`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::AttendanceLabelScope;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::AttendanceLabelId;
use athletica_core::values::kotlin_trim;
use i18n::refdata::{
    ATTENDANCE_LABEL_ALREADY_EXISTS, ATTENDANCE_LABEL_NAME_BLANK, ATTENDANCE_LABEL_NOT_FOUND,
};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

/// Метка посещаемости организации: уточняет отметку («опоздал», «болеет») и применима только к своему
/// состоянию отметки.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct AttendanceLabel {
    /// Идентификатор метки.
    id: AttendanceLabelId,
    /// Название; уникально в организации без учёта регистра.
    name: String,
    /// Состояние отметки, к которому метка применима; после создания не меняется.
    scope: AttendanceLabelScope,
    /// Порядок в справочнике.
    position: i32,
    /// Метка в архиве: не назначается новым отметкам, но остаётся на проставленных.
    is_archived: bool,
}

impl AttendanceLabel {
    /// Новая, ещё не сохранённая метка [id] с названием [name] и применимостью [scope] в конце справочника
    /// организации [ctx]; запись — [`AttendanceLabel::save`].
    pub async fn new(
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        id: AttendanceLabelId,
        name: &str,
        scope: AttendanceLabelScope,
    ) -> Result<Self, AppError> {
        let position: i32 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM attendance_labels WHERE org_id = $1",
        )
        .bind(ctx.org_id)
        .fetch_one(tx)
        .await?;
        Ok(Self {
            id,
            name: kotlin_trim(name).to_owned(),
            scope,
            position,
            is_archived: false,
        })
    }

    /// Идентификатор метки.
    pub fn id(&self) -> AttendanceLabelId {
        self.id
    }

    /// Состояние отметки, к которому метка применима.
    pub fn scope(&self) -> AttendanceLabelScope {
        self.scope
    }

    /// Название метки.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Порядок метки в справочнике.
    pub fn position(&self) -> i32 {
        self.position
    }

    /// Метка в архиве.
    pub fn is_archived(&self) -> bool {
        self.is_archived
    }

    /// Копия с названием [name] без пробелов по краям, без записи в БД.
    pub fn renamed(self, name: &str) -> Self {
        Self {
            name: kotlin_trim(name).to_owned(),
            ..self
        }
    }

    /// Копия с порядком [position], без записи в БД.
    pub fn moved_to(self, position: i32) -> Self {
        Self { position, ..self }
    }

    /// Копия в архиве, без записи в БД.
    pub fn archived(self) -> Self {
        Self {
            is_archived: true,
            ..self
        }
    }

    /// Копия, восстановленная из архива, без записи в БД.
    pub fn restored(self) -> Self {
        Self {
            is_archived: false,
            ..self
        }
    }

    /// Сохраняет метку в организации [ctx]: INSERT новой или UPDATE существующей; момент архивации — [now],
    /// у уже архивной метки он не меняется. Пустое название — `ATTENDANCE_LABEL_NAME_BLANK`, занятое в
    /// организации без учёта регистра — `ATTENDANCE_LABEL_ALREADY_EXISTS`. Пишет снимок в журнал аудита.
    pub async fn save(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<(), AppError> {
        athletica_core::ensure!(
            !kotlin_trim(&self.name).is_empty(),
            "ATTENDANCE_LABEL_NAME_BLANK",
            ATTENDANCE_LABEL_NAME_BLANK.get(ctx.lang)
        );
        sqlx::query(
            "INSERT INTO attendance_labels (id, org_id, name, scope, position, archived_at)
             VALUES ($1, $2, $3, $4, $5, CASE WHEN $6 THEN $7 END)
             ON CONFLICT (id) DO UPDATE
                 SET name = EXCLUDED.name,
                     position = EXCLUDED.position,
                     archived_at = CASE
                         WHEN NOT $6 THEN NULL
                         ELSE COALESCE(attendance_labels.archived_at, $7)
                     END
             WHERE attendance_labels.org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(&self.name)
        .bind(self.scope)
        .bind(self.position)
        .bind(self.is_archived)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await
        .on_violation("uq_attendance_labels_org_name", || {
            AppError::domain(
                "ATTENDANCE_LABEL_ALREADY_EXISTS",
                ATTENDANCE_LABEL_ALREADY_EXISTS.get(ctx.lang),
            )
        })?;
        let data = json!({
            "name": self.name,
            "scope": self.scope,
            "position": self.position,
            "isArchived": self.is_archived,
        });
        crate::audit::log(
            ctx,
            tx,
            crate::audit::AuditAction::Update,
            "attendance_label",
            self.id,
            Some(data),
        )
        .await
    }
}

/// Метка [id] организации [ctx], включая архивные; `ATTENDANCE_LABEL_NOT_FOUND`, если её нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: AttendanceLabelId,
) -> Result<AttendanceLabel, AppError> {
    let label = sqlx::query_as(
        "SELECT id, name, scope, position, archived_at IS NOT NULL AS is_archived
         FROM attendance_labels WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    Ok(athletica_core::ensure_some!(
        label,
        "ATTENDANCE_LABEL_NOT_FOUND",
        ATTENDANCE_LABEL_NOT_FOUND.get(ctx.lang)
    ))
}

/// Метки [ids] организации [ctx], включая архивные, по порядку справочника (`DbAttendanceLabels.byIds`);
/// повторы в [ids] не важны, хотя бы одной нет — `ATTENDANCE_LABEL_NOT_FOUND`.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[AttendanceLabelId],
) -> Result<Vec<AttendanceLabel>, AppError> {
    let mut distinct: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    distinct.sort_unstable();
    distinct.dedup();
    if distinct.is_empty() {
        return Ok(Vec::new());
    }
    let labels: Vec<AttendanceLabel> = sqlx::query_as(
        "SELECT id, name, scope, position, archived_at IS NOT NULL AS is_archived
         FROM attendance_labels WHERE id = ANY($1) AND org_id = $2 ORDER BY position, name",
    )
    .bind(&distinct)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    athletica_core::ensure!(
        labels.len() == distinct.len(),
        "ATTENDANCE_LABEL_NOT_FOUND",
        ATTENDANCE_LABEL_NOT_FOUND.get(ctx.lang)
    );
    Ok(labels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    fn moment() -> Timestamp {
        date(2026, 3, 1)
            .at(10, 0, 0, 0)
            .to_zoned(TimeZone::UTC)
            .unwrap()
            .timestamp()
    }

    async fn archived_at(tx: &mut PgConnection, id: AttendanceLabelId) -> Option<Timestamp> {
        sqlx::query_scalar::<_, Option<jiff_sqlx::Timestamp>>(
            "SELECT archived_at FROM attendance_labels WHERE id = $1",
        )
        .bind(id)
        .fetch_one(tx)
        .await
        .unwrap()
        .map(|moment| moment.to_jiff())
    }

    async fn created(
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        name: &str,
        scope: AttendanceLabelScope,
    ) -> Result<AttendanceLabel, AppError> {
        let label =
            AttendanceLabel::new(ctx, tx, AttendanceLabelId::generate(), name, scope).await?;
        label.save(ctx, tx, moment()).await?;
        Ok(label)
    }

    #[tokio::test]
    async fn new_label_goes_last_and_can_be_renamed_and_moved() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let first = created(&ctx, &mut tx, " Болеет ", AttendanceLabelScope::Absent)
            .await
            .unwrap();
        let second = created(&ctx, &mut tx, "Опоздал", AttendanceLabelScope::Present)
            .await
            .unwrap();
        assert_eq!(
            (first.name(), first.position(), second.position()),
            ("Болеет", 1, 2)
        );

        by_id(&ctx, &mut tx, first.id)
            .await
            .unwrap()
            .renamed("  Не предупредил ")
            .moved_to(3)
            .save(&ctx, &mut tx, moment())
            .await
            .unwrap();
        let moved = by_id(&ctx, &mut tx, first.id).await.unwrap();
        assert_eq!((moved.name(), moved.position()), ("Не предупредил", 3));
        assert_eq!(moved.scope, AttendanceLabelScope::Absent);
    }

    #[tokio::test]
    async fn archive_keeps_first_moment_and_restore_clears_it() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let label = created(&ctx, &mut tx, "Болеет", AttendanceLabelScope::Any)
            .await
            .unwrap();
        label
            .clone()
            .archived()
            .save(&ctx, &mut tx, moment())
            .await
            .unwrap();
        let later = moment() + jiff::SignedDuration::from_hours(1);
        by_id(&ctx, &mut tx, label.id)
            .await
            .unwrap()
            .archived()
            .save(&ctx, &mut tx, later)
            .await
            .unwrap();
        assert_eq!(archived_at(&mut tx, label.id).await, Some(moment()));
        assert!(by_id(&ctx, &mut tx, label.id).await.unwrap().is_archived());

        let id = label.id;
        label.restored().save(&ctx, &mut tx, later).await.unwrap();
        assert_eq!(archived_at(&mut tx, id).await, None);
        let data: serde_json::Value = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE entity_type = 'attendance_label' ORDER BY id DESC LIMIT 1 OFFSET 1",
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            data,
            json!({ "name": "Болеет", "scope": "ANY", "position": 1, "isArchived": true })
        );
    }

    #[tokio::test]
    async fn blank_or_taken_name_is_rejected() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let error = created(&ctx, &mut tx, "  ", AttendanceLabelScope::Any)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_NAME_BLANK");
        created(&ctx, &mut tx, "Болеет", AttendanceLabelScope::Absent)
            .await
            .unwrap();
        created(&other, &mut tx, "Болеет", AttendanceLabelScope::Absent)
            .await
            .unwrap();
        let error = created(&ctx, &mut tx, "БОЛЕЕТ", AttendanceLabelScope::Absent)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_ALREADY_EXISTS");

        let mut tx = db.pool.begin().await.unwrap();
        let error = by_id(&other, &mut tx, AttendanceLabelId::generate())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_NOT_FOUND");
    }
}
