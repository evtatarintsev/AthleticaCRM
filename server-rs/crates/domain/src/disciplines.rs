//! Дисциплины организации — аналог `domain/discipline` (`Disciplines`, `DbDiscipline`, `AuditDisciplines`).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::DisciplineId;
use athletica_core::values::NonBlankName;
use i18n::refdata::{DISCIPLINE_ALREADY_EXISTS, DISCIPLINE_NOT_FOUND};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::audit::{self, AuditAction};

/// Дисциплина организации.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Discipline {
    /// Идентификатор дисциплины.
    id: DisciplineId,
    /// Название дисциплины.
    name: String,
}

impl Discipline {
    /// Новая, ещё не сохранённая дисциплина [id] с названием [name]; запись — [`Discipline::save`].
    pub fn new(id: DisciplineId, name: NonBlankName) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }

    /// Идентификатор дисциплины.
    pub fn id(&self) -> DisciplineId {
        self.id
    }

    /// Название дисциплины.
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

    /// Сохраняет дисциплину в организации [ctx]: INSERT новой или UPDATE существующей; название, занятое в
    /// организации, — `DISCIPLINE_ALREADY_EXISTS`. Пишет снимок в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO disciplines (id, org_id, name) VALUES ($1, $2, $3)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
             WHERE disciplines.org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(&self.name)
        .execute(&mut *tx)
        .await
        .on_violation("disciplines_org_name_unique", || {
            AppError::domain(
                "DISCIPLINE_ALREADY_EXISTS",
                DISCIPLINE_ALREADY_EXISTS.get(ctx.lang),
            )
        })?;
        let data = json!({ "name": self.name });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "discipline",
            self.id,
            Some(data),
        )
        .await
    }

    /// Удаляет дисциплину из организации [ctx] и пишет удаление в журнал аудита.
    pub async fn delete(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query("DELETE FROM disciplines WHERE id = $1 AND org_id = $2")
            .bind(self.id)
            .bind(ctx.org_id)
            .execute(&mut *tx)
            .await?;
        audit::log(ctx, tx, AuditAction::Delete, "discipline", self.id, None).await
    }
}

/// Дисциплина [id] организации [ctx]; `DISCIPLINE_NOT_FOUND`, если его нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: DisciplineId,
) -> Result<Discipline, AppError> {
    let discipline = by_ids(ctx, tx, &[id]).await?.pop();
    Ok(athletica_core::ensure_some!(
        discipline,
        "DISCIPLINE_NOT_FOUND",
        DISCIPLINE_NOT_FOUND.get(ctx.lang)
    ))
}

/// Дисциплины [ids] организации [ctx], повторы не учитываются; `DISCIPLINE_NOT_FOUND`, если хотя бы одной нет.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[DisciplineId],
) -> Result<Vec<Discipline>, AppError> {
    let mut ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let disciplines: Vec<Discipline> =
        sqlx::query_as("SELECT id, name FROM disciplines WHERE id = ANY($1) AND org_id = $2")
            .bind(&ids)
            .bind(ctx.org_id)
            .fetch_all(tx)
            .await?;
    athletica_core::ensure!(
        disciplines.len() == ids.len(),
        "DISCIPLINE_NOT_FOUND",
        DISCIPLINE_NOT_FOUND.get(ctx.lang)
    );
    Ok(disciplines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    #[tokio::test]
    async fn saves_and_deletes_several_with_audit() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let ids = [DisciplineId::generate(), DisciplineId::generate()];
        Discipline::new(ids[0], name("Бокс"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        Discipline::new(ids[1], name("Самбо"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let mut tx = db.pool.begin().await.unwrap();
        let error = Discipline::new(DisciplineId::generate(), name("Бокс"))
            .save(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "DISCIPLINE_ALREADY_EXISTS");
        let mut tx = db.pool.begin().await.unwrap();
        for discipline in by_ids(&ctx, &mut tx, &[ids[0], ids[1], ids[0]])
            .await
            .unwrap()
        {
            discipline.delete(&ctx, &mut tx).await.unwrap();
        }
        let error = by_id(&ctx, &mut tx, ids[1]).await.unwrap_err();
        assert_eq!(error.code(), "DISCIPLINE_NOT_FOUND");
        let actions: Vec<String> = sqlx::query_scalar(
            "SELECT action_type FROM audit_logs WHERE entity_type = 'discipline' ORDER BY id",
        )
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(actions, ["update", "update", "delete", "delete"]);
    }
}
