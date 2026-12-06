//! Залы текущего филиала — аналог `domain/hall` (`Halls`, `DbHall`, `AuditHalls`).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::HallId;
use athletica_core::values::NonBlankName;
use i18n::refdata::{HALL_ALREADY_EXISTS, HALL_IN_USE, HALL_NOT_FOUND};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::audit::{self, AuditAction};

/// Зал филиала.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Hall {
    /// Идентификатор зала.
    id: HallId,
    /// Название зала.
    name: String,
}

impl Hall {
    /// Новый, ещё не сохранённый зал [id] с названием [name]; запись — [`Hall::save`].
    pub fn new(id: HallId, name: NonBlankName) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }

    /// Идентификатор зала.
    pub fn id(&self) -> HallId {
        self.id
    }

    /// Название зала.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Копия с названием [name], без записи в БД.
    pub fn renamed(self, name: NonBlankName) -> Self {
        Self {
            name: name.into(),
            ..self
        }
    }

    /// Сохраняет зал в текущем филиале [ctx]: INSERT нового или UPDATE существующего; название, занятое в
    /// филиале, — `HALL_ALREADY_EXISTS`. Пишет снимок в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
             WHERE halls.org_id = $2 AND halls.branch_id = $3",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(&self.name)
        .execute(&mut *tx)
        .await
        .on_violation("halls_org_branch_name_unique", || {
            AppError::domain("HALL_ALREADY_EXISTS", HALL_ALREADY_EXISTS.get(ctx.lang))
        })?;
        let data = json!({ "name": self.name });
        audit::log(ctx, tx, AuditAction::Update, "hall", self.id, Some(data)).await
    }

    /// Удаляет зал из текущего филиала [ctx] и пишет удаление в журнал аудита; зал в расписании или в
    /// занятиях — `HALL_IN_USE`.
    pub async fn delete(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        let in_use: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM schedule_slots WHERE hall_id = $1 AND org_id = $2)
                 OR EXISTS (SELECT 1 FROM sessions WHERE hall_id = $1 AND org_id = $2)",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .fetch_one(&mut *tx)
        .await?;
        athletica_core::ensure!(!in_use, "HALL_IN_USE", HALL_IN_USE.get(ctx.lang));
        sqlx::query("DELETE FROM halls WHERE id = $1 AND org_id = $2 AND branch_id = $3")
            .bind(self.id)
            .bind(ctx.org_id)
            .bind(ctx.branch_id)
            .execute(&mut *tx)
            .await?;
        audit::log(ctx, tx, AuditAction::Delete, "hall", self.id, None).await
    }
}

/// Зал [id] текущего филиала [ctx]; `HALL_NOT_FOUND`, если его нет.
pub async fn by_id(ctx: &EmployeeCtx, tx: &mut PgConnection, id: HallId) -> Result<Hall, AppError> {
    let hall = by_ids(ctx, tx, &[id]).await?.pop();
    Ok(athletica_core::ensure_some!(
        hall,
        "HALL_NOT_FOUND",
        HALL_NOT_FOUND.get(ctx.lang)
    ))
}

/// Залы [ids] текущего филиала [ctx], повторы не учитываются; `HALL_NOT_FOUND`, если хотя бы одного нет.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[HallId],
) -> Result<Vec<Hall>, AppError> {
    let mut ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let halls: Vec<Hall> = sqlx::query_as(
        "SELECT id, name FROM halls WHERE id = ANY($1) AND org_id = $2 AND branch_id = $3",
    )
    .bind(&ids)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_all(tx)
    .await?;
    athletica_core::ensure!(
        halls.len() == ids.len(),
        "HALL_NOT_FOUND",
        HALL_NOT_FOUND.get(ctx.lang)
    );
    Ok(halls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::ids::BranchId;
    use athletica_core::testing::TestDb;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    #[tokio::test]
    async fn hall_belongs_to_current_branch() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other_branch = EmployeeCtx {
            branch_id: BranchId::generate(),
            ..ctx.clone()
        };
        for branch in [ctx.branch_id, other_branch.branch_id] {
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)")
                .bind(branch)
                .bind(ctx.org_id)
                .bind(branch.to_string())
                .execute(&db.pool)
                .await
                .unwrap();
        }
        let mut tx = db.pool.begin().await.unwrap();
        let id = HallId::generate();
        Hall::new(id, name("Большой"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        Hall::new(HallId::generate(), name("Большой"))
            .save(&other_branch, &mut tx)
            .await
            .unwrap();

        let error = by_id(&other_branch, &mut tx, id).await.unwrap_err();
        assert_eq!(error.code(), "HALL_NOT_FOUND");
        let hall = by_id(&ctx, &mut tx, id).await.unwrap();
        hall.delete(&ctx, &mut tx).await.unwrap();
        assert!(by_ids(&ctx, &mut tx, &[id]).await.is_err());

        let error = Hall::new(HallId::generate(), name("Большой"))
            .save(&other_branch, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "HALL_ALREADY_EXISTS");
    }

    #[tokio::test]
    async fn hall_in_schedule_or_sessions_is_not_deleted() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&mut *tx)
            .await
            .unwrap();
        let hall = Hall::new(HallId::generate(), name("Малый"));
        hall.save(&ctx, &mut tx).await.unwrap();
        let group = uuid::Uuid::now_v7();
        sqlx::query(
            "INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Группа')",
        )
        .bind(group)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
             VALUES ($1, $2, 'MONDAY', '10:00', '11:00', $3, '[2026-01-01,)')",
        )
        .bind(ctx.org_id)
        .bind(group)
        .bind(hall.id())
        .execute(&mut *tx)
        .await
        .unwrap();

        let error = hall.delete(&ctx, &mut tx).await.unwrap_err();
        assert_eq!(error.code(), "HALL_IN_USE");
        assert_eq!(
            error.to_string(),
            "HALL_IN_USE: Зал используется в расписании или занятиях"
        );

        sqlx::query("DELETE FROM schedule_slots WHERE hall_id = $1")
            .bind(hall.id())
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO sessions (org_id, group_id, date, start_time, end_time, hall_id)
             VALUES ($1, $2, '2026-03-02', '10:00', '11:00', $3)",
        )
        .bind(ctx.org_id)
        .bind(group)
        .bind(hall.id())
        .execute(&mut *tx)
        .await
        .unwrap();
        let error = hall.delete(&ctx, &mut tx).await.unwrap_err();
        assert_eq!(error.code(), "HALL_IN_USE");
    }
}
