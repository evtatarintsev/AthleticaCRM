//! Справочники организации для экранов настроек: филиалы, залы, дисциплины, источники клиентов, метки
//! посещаемости. Аналог `list()` каталогов `domain/branch`, `hall`, `discipline`, `leadSource`, `attendance`.

use api::generated::models::{
    AttendanceLabelListResponse, AttendanceLabelSchema, BranchDetailResponse, BranchListResponse,
    DisciplineDetailResponse, DisciplineListResponse, HallDetailResponse, HallListResponse,
    LeadSourceDetailResponse, LeadSourceListResponse,
};
use athletica_core::auth::{BranchAccess, EmployeeCtx};
use athletica_core::enums::AttendanceLabelScope;
use athletica_core::errors::AppError;
use athletica_core::ids::{AttendanceLabelId, BranchId, DisciplineId, HallId, LeadSourceId};
use sqlx::PgConnection;
use uuid::Uuid;

/// Филиалы, доступные сотруднику [ctx], по названию: при доступе ко всем — все филиалы организации, иначе
/// только назначенные.
pub async fn branches(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<BranchListResponse, AppError> {
    let selected: Option<Vec<Uuid>> = match &ctx.employee.available_branches {
        BranchAccess::All => None,
        BranchAccess::Selected(ids) => Some(ids.iter().map(|id| id.0).collect()),
    };
    let rows: Vec<(BranchId, String)> = sqlx::query_as(
        "SELECT id, name FROM branches
         WHERE org_id = $1 AND ($2::uuid[] IS NULL OR id = ANY($2))
         ORDER BY name",
    )
    .bind(ctx.org_id)
    .bind(selected)
    .fetch_all(conn)
    .await?;
    let branches = rows
        .into_iter()
        .map(|(id, name)| BranchDetailResponse { id, name })
        .collect();
    Ok(BranchListResponse { branches })
}

/// Залы текущего филиала [ctx] по названию.
pub async fn halls(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<HallListResponse, AppError> {
    let rows: Vec<(HallId, String)> = sqlx::query_as(
        "SELECT id, name FROM halls WHERE org_id = $1 AND branch_id = $2 ORDER BY name",
    )
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_all(conn)
    .await?;
    let halls = rows
        .into_iter()
        .map(|(id, name)| HallDetailResponse { id, name })
        .collect();
    Ok(HallListResponse { halls })
}

/// Дисциплины организации [ctx] по названию.
pub async fn disciplines(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<DisciplineListResponse, AppError> {
    let rows: Vec<(DisciplineId, String)> =
        sqlx::query_as("SELECT id, name FROM disciplines WHERE org_id = $1 ORDER BY name")
            .bind(ctx.org_id)
            .fetch_all(conn)
            .await?;
    let disciplines = rows
        .into_iter()
        .map(|(id, name)| DisciplineDetailResponse { id, name })
        .collect();
    Ok(DisciplineListResponse { disciplines })
}

/// Источники привлечения клиентов организации [ctx] по названию, с пояснениями.
pub async fn lead_sources(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<LeadSourceListResponse, AppError> {
    let rows: Vec<(LeadSourceId, String, String)> = sqlx::query_as(
        "SELECT id, name, description FROM lead_sources WHERE org_id = $1 ORDER BY name",
    )
    .bind(ctx.org_id)
    .fetch_all(conn)
    .await?;
    let lead_sources = rows
        .into_iter()
        .map(|(id, name, description)| LeadSourceDetailResponse {
            id,
            name,
            description,
        })
        .collect();
    Ok(LeadSourceListResponse { lead_sources })
}

/// Метки посещаемости организации [ctx] по порядку, затем по названию; архивные — только при
/// [include_archived].
pub async fn attendance_labels(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    include_archived: bool,
) -> Result<AttendanceLabelListResponse, AppError> {
    let rows: Vec<(AttendanceLabelId, String, AttendanceLabelScope, i32, bool)> = sqlx::query_as(
        "SELECT id, name, scope, position, archived_at IS NOT NULL
         FROM attendance_labels
         WHERE org_id = $1 AND ($2 OR archived_at IS NULL)
         ORDER BY position, name",
    )
    .bind(ctx.org_id)
    .bind(include_archived)
    .fetch_all(conn)
    .await?;
    let labels = rows
        .into_iter()
        .map(
            |(id, name, scope, position, is_archived)| AttendanceLabelSchema {
                id,
                name,
                scope,
                position,
                is_archived,
            },
        )
        .collect();
    Ok(AttendanceLabelListResponse { labels })
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    /// Выполняет [sql] с параметрами-строками [params] — наполнение базы теста.
    async fn exec(db: &TestDb, sql: &str, params: &[&str]) {
        let mut query = sqlx::query(sql);
        for param in params {
            query = query.bind(*param);
        }
        query.execute(&db.pool).await.unwrap();
    }

    #[tokio::test]
    async fn branches_respect_employee_access() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let (north, south) = (BranchId::generate(), BranchId::generate());
        let org = ctx.org_id.to_string();
        for (id, name, org) in [
            (north.to_string(), "Север", org.as_str()),
            (south.to_string(), "Юг", org.as_str()),
            (BranchId::generate().to_string(), "Восток", org.as_str()),
            (
                BranchId::generate().to_string(),
                "Чужой",
                &other.org_id.to_string(),
            ),
        ] {
            exec(
                &db,
                "INSERT INTO branches (id, org_id, name) VALUES ($1::uuid, $2::uuid, $3)",
                &[&id, org, name],
            )
            .await;
        }
        let mut conn = db.pool.acquire().await.unwrap();
        let names = |list: BranchListResponse| {
            list.branches
                .into_iter()
                .map(|it| it.name)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            names(branches(&ctx, &mut conn).await.unwrap()),
            ["Восток", "Север", "Юг"]
        );
        let mut selected = ctx.clone();
        selected.employee.available_branches = BranchAccess::Selected(vec![south, north]);
        assert_eq!(
            names(branches(&selected, &mut conn).await.unwrap()),
            ["Север", "Юг"]
        );
        selected.employee.available_branches = BranchAccess::Selected(vec![]);
        assert!(
            branches(&selected, &mut conn)
                .await
                .unwrap()
                .branches
                .is_empty()
        );
    }

    #[tokio::test]
    async fn halls_disciplines_and_lead_sources_are_scoped_and_sorted() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let (org, other_org) = (ctx.org_id.to_string(), other.org_id.to_string());
        let (branch, other_branch) = (ctx.branch_id.to_string(), BranchId::generate().to_string());
        for (id, name) in [(&branch, "Центр"), (&other_branch, "Север")] {
            exec(
                &db,
                "INSERT INTO branches (id, org_id, name) VALUES ($1::uuid, $2::uuid, $3)",
                &[id, &org, name],
            )
            .await;
        }
        for (branch, name) in [
            (&branch, "Малый"),
            (&branch, "Большой"),
            (&other_branch, "Другой филиал"),
        ] {
            exec(
                &db,
                "INSERT INTO halls (org_id, branch_id, name) VALUES ($1::uuid, $2::uuid, $3)",
                &[&org, branch, name],
            )
            .await;
        }
        for (org, name) in [(&org, "Хоккей"), (&org, "Бокс"), (&other_org, "Чужая")]
        {
            exec(
                &db,
                "INSERT INTO disciplines (org_id, name) VALUES ($1::uuid, $2)",
                &[org, name],
            )
            .await;
            exec(
                &db,
                "INSERT INTO lead_sources (org_id, name, description) VALUES ($1::uuid, $2, $2 || '!')",
                &[org, name],
            )
            .await;
        }
        let mut conn = db.pool.acquire().await.unwrap();

        let halls = halls(&ctx, &mut conn).await.unwrap().halls;
        assert_eq!(
            halls.iter().map(|it| it.name.as_str()).collect::<Vec<_>>(),
            ["Большой", "Малый"]
        );
        let disciplines = disciplines(&ctx, &mut conn).await.unwrap().disciplines;
        assert_eq!(
            disciplines
                .iter()
                .map(|it| it.name.as_str())
                .collect::<Vec<_>>(),
            ["Бокс", "Хоккей"]
        );
        let sources = lead_sources(&ctx, &mut conn).await.unwrap().lead_sources;
        let sources: Vec<_> = sources
            .iter()
            .map(|it| (it.name.as_str(), it.description.as_str()))
            .collect();
        assert_eq!(sources, [("Бокс", "Бокс!"), ("Хоккей", "Хоккей!")]);
    }

    #[tokio::test]
    async fn attendance_labels_hide_archived_unless_asked() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let org = ctx.org_id.to_string();
        for (name, scope, position, archived) in [
            ("Опоздал", "present", "1", "false"),
            ("Болеет", "absent", "1", "false"),
            ("Прогул", "absent", "2", "true"),
        ] {
            exec(
                &db,
                "INSERT INTO attendance_labels (org_id, name, scope, position, archived_at)
                 VALUES ($1::uuid, $2, $3::attendance_label_scope, $4::int, CASE WHEN $5::bool THEN TIMESTAMPTZ '2026-01-01 00:00Z' END)",
                &[&org, name, scope, position, archived],
            )
            .await;
        }
        let mut conn = db.pool.acquire().await.unwrap();

        let active = attendance_labels(&ctx, &mut conn, false)
            .await
            .unwrap()
            .labels;
        let active: Vec<_> = active
            .iter()
            .map(|it| (it.name.as_str(), it.scope, it.position))
            .collect();
        assert_eq!(
            active,
            [
                ("Болеет", AttendanceLabelScope::Absent, 1),
                ("Опоздал", AttendanceLabelScope::Present, 1)
            ]
        );
        let all = attendance_labels(&ctx, &mut conn, true)
            .await
            .unwrap()
            .labels;
        assert_eq!(
            all.iter().map(|it| it.is_archived).collect::<Vec<_>>(),
            [false, false, true]
        );
        let other = db.ctx().await.unwrap();
        assert!(
            attendance_labels(&other, &mut conn, true)
                .await
                .unwrap()
                .labels
                .is_empty()
        );
    }
}
