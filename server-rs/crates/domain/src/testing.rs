//! Фикстура DB-тестов абонементов — аналог Kotlin `MembershipFixture` и `DebitFixture`: организация в UTC,
//! выдающий сотрудник-владелец, филиал, группа и зал, выдача абонементов, занятия и отметки журнала, сверка
//! списаний от имени системы.

use athletica_core::auth::{Actor, EmployeeCtx, SystemCtx};
use athletica_core::enums::{CloseMode, DurationUnit};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BranchId, ClientId, GroupId, HallId, MembershipId, SaleId, SessionId, TariffPlanId,
};
use athletica_core::money::Money;
use athletica_core::testing::TestDb;
use athletica_core::values::PositiveInt;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use jiff_sqlx::ToSqlx;

use crate::ledger::Ledger;
use crate::memberships::{
    self, Activation, AppliedDebit, IssueParams, Membership, MembershipDuration,
};

/// Условия выдачи абонемента в тесте; по умолчанию — как `MembershipFixture.issue`: «сразу», вручную, 8 занятий,
/// 1 месяц, выдан 16.10.2026, «8 занятий», группа фикстуры.
#[derive(Debug, Clone)]
pub struct Issue {
    /// Режим активации.
    pub activation: Activation,
    /// Режим закрытия.
    pub close_mode: CloseMode,
    /// Занятий; `None` — безлимит.
    pub sessions: Option<i32>,
    /// Срок.
    pub duration: MembershipDuration,
    /// Дата выдачи.
    pub issued_on: Date,
    /// Название.
    pub name: String,
    /// Группы; `None` — группа фикстуры.
    pub group_ids: Option<Vec<GroupId>>,
}

impl Default for Issue {
    fn default() -> Self {
        Self {
            activation: Activation::Immediate,
            close_mode: CloseMode::Manual,
            sessions: Some(8),
            duration: MembershipDuration {
                value: 1,
                unit: DurationUnit::Months,
            },
            issued_on: date(2026, 10, 16),
            name: "8 занятий".into(),
            group_ids: None,
        }
    }
}

/// Окружение абонементов на своей тестовой базе.
pub struct MembershipFixture {
    /// Тестовая база.
    pub db: TestDb,
    /// Выдающий сотрудник (владелец организации), текущий филиал — [`Self::branch_id`].
    pub ctx: EmployeeCtx,
    /// Системный контекст организации.
    pub system: SystemCtx,
    /// Филиал.
    pub branch_id: BranchId,
    /// Группа абонементов по умолчанию.
    pub group_id: GroupId,
    /// Зал занятий.
    pub hall_id: HallId,
}

impl MembershipFixture {
    /// Создаёт организацию в UTC, сотрудника-владельца, филиал «Центр», группу «Дети 7–9» и зал.
    pub async fn new() -> anyhow::Result<Self> {
        let db = TestDb::new().await?;
        let mut ctx = db.ctx().await?;
        ctx.employee.is_owner = true;
        db.insert_employee(&ctx).await?;
        sqlx::query("UPDATE organizations SET timezone = 'UTC', currency = 'RUB' WHERE id = $1")
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await?;
        let branch_id = ctx.branch_id;
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await?;
        let hall_id = HallId::generate();
        sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Зал')")
            .bind(hall_id)
            .bind(ctx.org_id)
            .bind(branch_id)
            .execute(&db.pool)
            .await?;
        let system = SystemCtx {
            org_id: ctx.org_id,
            currency: ctx.currency,
        };
        let mut fixture = Self {
            db,
            ctx,
            system,
            branch_id,
            group_id: GroupId::generate(),
            hall_id,
        };
        fixture.group_id = fixture.group("Дети 7–9").await?;
        Ok(fixture)
    }

    /// Полдень даты [day] в UTC — «сейчас» теста.
    pub fn noon(day: Date) -> anyhow::Result<Timestamp> {
        Ok(day.at(12, 0, 0, 0).in_tz("UTC")?.timestamp())
    }

    /// Группа [name] в филиале фикстуры.
    pub async fn group(&self, name: &str) -> anyhow::Result<GroupId> {
        self.group_of(&self.ctx, name).await
    }

    /// Группа [name] в филиале сотрудника [ctx].
    async fn group_of(&self, ctx: &EmployeeCtx, name: &str) -> anyhow::Result<GroupId> {
        let id = GroupId::generate();
        sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
            .bind(id)
            .bind(ctx.org_id)
            .bind(ctx.branch_id)
            .bind(name)
            .execute(&self.db.pool)
            .await?;
        Ok(id)
    }

    /// Активный клиент «Иван».
    pub async fn client(&self) -> anyhow::Result<ClientId> {
        self.client_of(&self.ctx).await
    }

    /// Активный клиент «Иван» организации сотрудника [ctx].
    pub async fn client_of(&self, ctx: &EmployeeCtx) -> anyhow::Result<ClientId> {
        let id = ClientId::generate();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Иван', 'MALE')",
        )
        .bind(id)
        .bind(ctx.org_id)
        .execute(&self.db.pool)
        .await?;
        Ok(id)
    }

    /// Другая организация в той же базе: её сотрудник-владелец, филиал и группа «Чужая».
    pub async fn other_org(&self) -> anyhow::Result<(EmployeeCtx, GroupId)> {
        let mut ctx = self.db.ctx().await?;
        ctx.employee.is_owner = true;
        self.db.insert_employee(&ctx).await?;
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Чужой')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&self.db.pool)
            .await?;
        let group = self.group_of(&ctx, "Чужая").await?;
        Ok((ctx, group))
    }

    /// Выдаёт абонемент [issue] клиенту [client] от имени сотрудника фикстуры по тарифу [tariff] в день выдачи;
    /// ошибка домена — `Err`.
    pub async fn try_issue_with_tariff(
        &self,
        client: ClientId,
        issue: Issue,
        tariff: Option<TariffPlanId>,
    ) -> anyhow::Result<Result<Membership, AppError>> {
        self.try_issue_as(&self.ctx, self.group_id, client, issue, tariff)
            .await
    }

    /// Выдаёт абонемент [issue] клиенту [client] от имени сотрудника [ctx] (группа по умолчанию — [group]) по
    /// тарифу [tariff] в день выдачи; ошибка домена — `Err`.
    pub async fn try_issue_as(
        &self,
        ctx: &EmployeeCtx,
        group: GroupId,
        client: ClientId,
        issue: Issue,
        tariff: Option<TariffPlanId>,
    ) -> anyhow::Result<Result<Membership, AppError>> {
        let mut tx = self.db.pool.begin().await?;
        let ledger = Ledger::new(Self::noon(issue.issued_on)?);
        let params = IssueParams {
            id: MembershipId::generate(),
            client_id: client,
            tariff_plan_id: tariff,
            name: issue.name,
            sessions: issue.sessions.map(PositiveInt::try_from).transpose()?,
            group_ids: issue.group_ids.unwrap_or_else(|| vec![group]),
            duration: issue.duration,
            price: Money::new(400_000, ctx.currency),
            activation: issue.activation,
            close_mode: issue.close_mode,
            issued_on: issue.issued_on,
        };
        let result = memberships::issue(ctx, &mut tx, &ledger, params, SaleId::generate()).await;
        if result.is_ok() {
            tx.commit().await?;
        }
        Ok(result)
    }

    /// Выдаёт абонемент [issue] клиенту [client]; ошибка домена — провал теста.
    pub async fn issue(&self, client: ClientId, issue: Issue) -> anyhow::Result<Membership> {
        Ok(self.try_issue_with_tariff(client, issue, None).await??)
    }

    /// Абонемент [id], прочитанный от имени системы.
    pub async fn reload(&self, id: MembershipId) -> anyhow::Result<Membership> {
        let mut conn = self.db.pool.acquire().await?;
        Ok(memberships::by_id(Actor::System(&self.system), &mut conn, id).await?)
    }

    /// Ставит остаток занятий абонемента [id] напрямую.
    pub async fn set_remaining(&self, id: MembershipId, remaining: i32) -> anyhow::Result<()> {
        sqlx::query("UPDATE memberships SET sessions_remaining = $1 WHERE id = $2")
            .bind(remaining)
            .bind(id)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }

    /// Ставит срок абонемента [id] напрямую.
    pub async fn set_term(&self, id: MembershipId, start: Date, end: Date) -> anyhow::Result<()> {
        sqlx::query("UPDATE memberships SET start_date = $1, end_date = $2 WHERE id = $3")
            .bind(start.to_sqlx())
            .bind(end.to_sqlx())
            .bind(id)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }

    /// Ставит абонементу [id] заморозку [start]..[end] с причиной «отпуск» напрямую.
    pub async fn set_freeze(&self, id: MembershipId, start: Date, end: Date) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE memberships SET freeze_start = $1, freeze_end = $2, freeze_reason = 'отпуск' WHERE id = $3",
        )
        .bind(start.to_sqlx())
        .bind(end.to_sqlx())
        .bind(id)
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    /// Виды записей истории абонемента [id] от старых к новым.
    pub async fn event_kinds(&self, id: MembershipId) -> anyhow::Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT kind FROM membership_events WHERE membership_id = $1 ORDER BY occurred_at, id",
        )
        .bind(id)
        .fetch_all(&self.db.pool)
        .await?)
    }

    /// Занятие группы [group] от [day] со статусом [status] (`scheduled`, `completed`).
    pub async fn session_in(
        &self,
        group: GroupId,
        day: Date,
        status: &str,
    ) -> anyhow::Result<SessionId> {
        let id = SessionId::generate();
        sqlx::query(
            "INSERT INTO sessions (id, org_id, group_id, hall_id, date, start_time, end_time, status)
             VALUES ($1, $2, $3, $4, $5, '10:00', '11:00', CAST($6 AS session_status))",
        )
        .bind(id)
        .bind(self.ctx.org_id)
        .bind(group)
        .bind(self.hall_id)
        .bind(day.to_sqlx())
        .bind(status)
        .execute(&self.db.pool)
        .await?;
        Ok(id)
    }

    /// Проведённое занятие группы фикстуры от [day].
    pub async fn session(&self, day: Date) -> anyhow::Result<SessionId> {
        self.session_in(self.group_id, day, "completed").await
    }

    /// Меняет статус занятия [session].
    pub async fn set_status(&self, session: SessionId, status: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE sessions SET status = CAST($1 AS session_status) WHERE id = $2")
            .bind(status)
            .bind(session)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }

    /// Ставит клиенту [client] в занятии [session] отметку [presence] (`present`, `absent`, `None`).
    pub async fn mark(
        &self,
        session: SessionId,
        client: ClientId,
        presence: Option<&str>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO session_attendance (session_id, client_id, kind, presence)
             VALUES ($1, $2, 'regular', CAST($3 AS attendance_presence))
             ON CONFLICT (session_id, client_id) DO UPDATE SET presence = EXCLUDED.presence",
        )
        .bind(session)
        .bind(client)
        .bind(presence)
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }

    /// Сверяет списание участия от имени системы в своей транзакции, как обработчик события, при «сегодня» [today];
    /// ошибка — откат.
    pub async fn reconcile(
        &self,
        session: SessionId,
        client: ClientId,
        today: Date,
    ) -> anyhow::Result<Result<Option<AppliedDebit>, AppError>> {
        let mut tx = self.db.pool.begin().await?;
        let result = memberships::reconcile_debit(
            Actor::System(&self.system),
            &mut tx,
            session,
            client,
            today,
            Self::noon(today)?,
        )
        .await;
        if result.is_ok() {
            tx.commit().await?;
        }
        Ok(result)
    }

    /// Абонемент действующего списания за участие; `None` — списания нет.
    pub async fn debited_from(
        &self,
        session: SessionId,
        client: ClientId,
    ) -> anyhow::Result<Option<MembershipId>> {
        Ok(sqlx::query_scalar(
            "SELECT membership_id FROM membership_debits WHERE session_id = $1 AND client_id = $2 AND reversed_at IS NULL",
        )
        .bind(session)
        .bind(client)
        .fetch_optional(&self.db.pool)
        .await?)
    }

    /// Число всех списаний (с возвращёнными) за участие.
    pub async fn debit_rows(&self, session: SessionId, client: ClientId) -> anyhow::Result<i64> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(*) FROM membership_debits WHERE session_id = $1 AND client_id = $2",
        )
        .bind(session)
        .bind(client)
        .fetch_one(&self.db.pool)
        .await?)
    }
}
