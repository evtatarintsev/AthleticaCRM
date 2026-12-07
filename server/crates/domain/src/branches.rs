//! Филиалы организации — аналог `domain/branch` (`Branches`, `DbBranch`, `AuditBranches`).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::BranchId;
use athletica_core::values::NonBlankName;
use i18n::refdata::{BRANCH_ALREADY_EXISTS, BRANCH_NOT_FOUND};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::audit::{self, AuditAction};

/// Филиал организации.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Branch {
    /// Идентификатор филиала.
    id: BranchId,
    /// Название филиала.
    name: String,
}

impl Branch {
    /// Новый, ещё не сохранённый филиал [id] с названием [name]; запись — [`Branch::save`].
    pub fn new(id: BranchId, name: NonBlankName) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }

    /// Идентификатор филиала.
    pub fn id(&self) -> BranchId {
        self.id
    }

    /// Название филиала.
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

    /// Сохраняет филиал в организации [ctx]: INSERT нового или UPDATE существующего; название, занятое в
    /// организации, — `BRANCH_ALREADY_EXISTS`. Пишет снимок в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
             WHERE branches.org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(&self.name)
        .execute(&mut *tx)
        .await
        .on_violation("branches_org_name_unique", || {
            AppError::domain("BRANCH_ALREADY_EXISTS", BRANCH_ALREADY_EXISTS.get(ctx.lang))
        })?;
        let data = json!({ "name": self.name });
        audit::log(ctx, tx, AuditAction::Update, "branch", self.id, Some(data)).await
    }

    /// Удаляет филиал из организации [ctx] и пишет удаление в журнал аудита.
    pub async fn delete(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query("DELETE FROM branches WHERE id = $1 AND org_id = $2")
            .bind(self.id)
            .bind(ctx.org_id)
            .execute(&mut *tx)
            .await?;
        audit::log(ctx, tx, AuditAction::Delete, "branch", self.id, None).await
    }
}

/// Филиал [id] организации [ctx]; `BRANCH_NOT_FOUND`, если его нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: BranchId,
) -> Result<Branch, AppError> {
    let branch = by_ids(ctx, tx, &[id]).await?.pop();
    Ok(athletica_core::ensure_some!(
        branch,
        "BRANCH_NOT_FOUND",
        BRANCH_NOT_FOUND.get(ctx.lang)
    ))
}

/// Филиалы [ids] организации [ctx], повторы не учитываются; `BRANCH_NOT_FOUND`, если хотя бы одного нет.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[BranchId],
) -> Result<Vec<Branch>, AppError> {
    let mut ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let branches: Vec<Branch> =
        sqlx::query_as("SELECT id, name FROM branches WHERE id = ANY($1) AND org_id = $2")
            .bind(&ids)
            .bind(ctx.org_id)
            .fetch_all(tx)
            .await?;
    athletica_core::ensure!(
        branches.len() == ids.len(),
        "BRANCH_NOT_FOUND",
        BRANCH_NOT_FOUND.get(ctx.lang)
    );
    Ok(branches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    #[tokio::test]
    async fn saves_renames_and_deletes_with_audit() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = BranchId::generate();

        Branch::new(id, name("Центр"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        let renamed = by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .renamed(name(" Север "));
        renamed.save(&ctx, &mut tx).await.unwrap();
        assert_eq!(by_id(&ctx, &mut tx, id).await.unwrap().name(), "Север");
        renamed.delete(&ctx, &mut tx).await.unwrap();

        let audit: Vec<(String, Option<serde_json::Value>)> = sqlx::query_as(
            "SELECT action_type, data FROM audit_logs WHERE entity_type = 'branch' AND entity_id = $1 ORDER BY id",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            audit,
            vec![
                ("update".into(), Some(json!({ "name": "Центр" }))),
                ("update".into(), Some(json!({ "name": "Север" }))),
                ("delete".into(), None),
            ]
        );
        let error = by_id(&ctx, &mut tx, id).await.unwrap_err();
        assert_eq!(error.code(), "BRANCH_NOT_FOUND");
    }

    #[tokio::test]
    async fn name_taken_in_org_is_rejected_but_free_in_other_org() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        Branch::new(BranchId::generate(), name("Центр"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();

        let error = Branch::new(BranchId::generate(), name("Центр"))
            .save(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "BRANCH_ALREADY_EXISTS");
        let mut tx = db.pool.begin().await.unwrap();
        Branch::new(BranchId::generate(), name("Центр"))
            .save(&other, &mut tx)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn other_org_branch_is_not_found_and_not_overwritten() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = BranchId::generate();
        Branch::new(id, name("Центр"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();

        let error = by_ids(&other, &mut tx, &[id, id]).await.unwrap_err();
        assert_eq!(error.code(), "BRANCH_NOT_FOUND");
        Branch::new(id, name("Чужой"))
            .save(&other, &mut tx)
            .await
            .unwrap();
        assert_eq!(by_id(&ctx, &mut tx, id).await.unwrap().name(), "Центр");
        assert!(by_ids(&ctx, &mut tx, &[]).await.unwrap().is_empty());
    }
}
