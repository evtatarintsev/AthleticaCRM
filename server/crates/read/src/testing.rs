//! Фикстура DB-тестов проекций занятий: организация в поясе Москвы, филиал контекста с залом, группы,
//! занятия и сотрудники.
#![allow(clippy::unwrap_used, reason = "тестовая фикстура")]

use athletica_core::auth::EmployeeCtx;
use athletica_core::ids::{BranchId, EmployeeId, GroupId, HallId, SessionId};
use athletica_core::testing::TestDb;
use jiff::ToSpan;
use jiff::civil::{Date, Time};
use jiff_sqlx::ToSqlx;

/// Организация (пояс — Москва) с филиалом контекста и залом «Большой» в нём.
pub(crate) struct SessionFixture {
    /// База теста.
    pub(crate) db: TestDb,
    /// Контекст сотрудника филиала.
    pub(crate) ctx: EmployeeCtx,
    /// Зал филиала контекста.
    pub(crate) hall: HallId,
}

impl SessionFixture {
    /// Новая организация с филиалом и залом.
    pub(crate) async fn new() -> Self {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        sqlx::query("UPDATE organizations SET timezone = 'Europe/Moscow' WHERE id = $1")
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let mut fixture = Self {
            db,
            ctx,
            hall: HallId::generate(),
        };
        fixture.hall = fixture.hall_in(fixture.ctx.branch_id, "Большой").await;
        fixture
    }

    /// Новый филиал [name] организации.
    pub(crate) async fn branch(&self, name: &str) -> BranchId {
        let id = BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
        id
    }

    /// Новый зал [name] филиала [branch_id].
    pub(crate) async fn hall_in(&self, branch_id: BranchId, name: &str) -> HallId {
        let id = HallId::generate();
        sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(branch_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
        id
    }

    /// Новая группа [name] филиала [branch_id].
    pub(crate) async fn group(&self, name: &str, branch_id: BranchId) -> GroupId {
        let id = GroupId::generate();
        sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(branch_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
        id
    }

    /// Новый сотрудник [name] организации.
    pub(crate) async fn employee(&self, name: &str) -> EmployeeId {
        let id = EmployeeId::generate();
        sqlx::query("INSERT INTO employees (id, org_id, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
        id
    }

    /// Разовое занятие группы [group_id] на [date] с [start] длиной час в зале фикстуры.
    pub(crate) async fn session(&self, group_id: GroupId, date: Date, start: Time) -> SessionId {
        self.session_in(group_id, date, start, self.hall).await
    }

    /// Разовое занятие группы [group_id] на [date] с [start] длиной час в зале [hall_id].
    pub(crate) async fn session_in(
        &self,
        group_id: GroupId,
        date: Date,
        start: Time,
        hall_id: HallId,
    ) -> SessionId {
        let id = SessionId::generate();
        sqlx::query(
            "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(self.ctx.org_id)
        .bind(group_id)
        .bind(date.to_sqlx())
        .bind(start.to_sqlx())
        .bind(start.checked_add(1.hour()).unwrap().to_sqlx())
        .bind(hall_id)
        .execute(&self.db.pool)
        .await
        .unwrap();
        id
    }

    /// Ставит занятию [id] статус [status] (`scheduled`, `completed`, `cancelled`).
    pub(crate) async fn set_status(&self, id: SessionId, status: &str) {
        sqlx::query("UPDATE sessions SET status = $2::session_status WHERE id = $1")
            .bind(id)
            .bind(status)
            .execute(&self.db.pool)
            .await
            .unwrap();
    }
}
