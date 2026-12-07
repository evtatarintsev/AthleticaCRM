//! Фикстура DB-тестов абонементов — аналог Kotlin `MembershipFixture` и `DebitFixture`: организация в UTC,
//! выдающий сотрудник-владелец, филиал, группа и зал, выдача абонементов, занятия и отметки журнала, сверка
//! списаний от имени системы. Данные переписки — [`MessagingFixture`].

use athletica_core::auth::{Actor, EmployeeCtx, SystemCtx};
use athletica_core::enums::{CloseMode, ContactType, DurationUnit, SaleItemKind};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BranchId, CashAccountId, CashArticleId, ChannelIntegrationId, ClientContactId, ClientId,
    GroupId, HallId, InboundReceiptId, LedgerTransactionId, MembershipId, OrgId, SaleId, SessionId,
    TariffPlanId,
};
use athletica_core::messaging::ChannelConfig;
use athletica_core::money::Money;
use athletica_core::testing::TestDb;
use athletica_core::values::PositiveInt;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use jiff_sqlx::ToSqlx;

use rust_decimal::Decimal;
use sqlx::PgConnection;

use crate::client_payments::{self, Payment};
use crate::ledger::{Ledger, LedgerOwner};
use crate::memberships::{
    self, Activation, AppliedDebit, IssueParams, Membership, MembershipDuration,
};
use crate::sales::{self, SaleLine};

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

/// Окружение денежных тестов — аналог настройки `FinanceTest`: организация [`MembershipFixture`], общие кассы
/// «Cash» и «Bank», системные статьи `client_receipts` и `client_refunds`, статьи «Аренда» (расход) и «Прочие
/// доходы» (приход), активный клиент. «Сегодня» — 16.10.2026.
pub struct FinanceFixture {
    /// Окружение организации.
    pub f: MembershipFixture,
    /// Касса «Cash».
    pub cash: CashAccountId,
    /// Касса «Bank».
    pub bank: CashAccountId,
    /// Клиент.
    pub client: ClientId,
    /// Статья расхода «Аренда».
    pub rent: CashArticleId,
    /// Статья прихода «Прочие доходы».
    pub other_income: CashArticleId,
}

impl FinanceFixture {
    /// День операций.
    pub fn today() -> Date {
        date(2026, 10, 16)
    }

    /// Книга на полдень [`Self::today`].
    pub fn ledger() -> anyhow::Result<Ledger> {
        Ok(Ledger::new(MembershipFixture::noon(Self::today())?))
    }

    /// Создаёт организацию, кассы, статьи и клиента.
    pub async fn new() -> anyhow::Result<Self> {
        let f = MembershipFixture::new().await?;
        let org = f.ctx.org_id;
        let cash = Self::cash_account_of(&f, org, None).await?;
        let bank = Self::cash_account_of(&f, org, None).await?;
        sqlx::query(
            "INSERT INTO cash_articles (org_id, name, direction, system_code) VALUES
             ($1, 'Поступления от клиентов', 'income', 'client_receipts'),
             ($1, 'Возвраты клиентам', 'expense', 'client_refunds')",
        )
        .bind(org)
        .execute(&f.db.pool)
        .await?;
        let rent = Self::article_of(&f, org, "Аренда", "expense").await?;
        let other_income = Self::article_of(&f, org, "Прочие доходы", "income").await?;
        let client = f.client().await?;
        Ok(Self {
            f,
            cash,
            bank,
            client,
            rent,
            other_income,
        })
    }

    /// Касса организации [org] в филиале [branch] (`None` — общая).
    pub async fn cash_account(
        &self,
        org: OrgId,
        branch: Option<BranchId>,
    ) -> anyhow::Result<CashAccountId> {
        Self::cash_account_of(&self.f, org, branch).await
    }

    async fn cash_account_of(
        f: &MembershipFixture,
        org: OrgId,
        branch: Option<BranchId>,
    ) -> anyhow::Result<CashAccountId> {
        let id = CashAccountId::generate();
        sqlx::query(
            "INSERT INTO cash_accounts (id, org_id, name, kind, branch_id) VALUES ($1, $2, $3, 'cash', $4)",
        )
        .bind(id)
        .bind(org)
        .bind(id.to_string())
        .bind(branch)
        .execute(&f.db.pool)
        .await?;
        Ok(id)
    }

    /// Статья [name] направления [direction] (`income`/`expense`) организации [org].
    pub async fn article(
        &self,
        org: OrgId,
        name: &str,
        direction: &str,
    ) -> anyhow::Result<CashArticleId> {
        Self::article_of(&self.f, org, name, direction).await
    }

    async fn article_of(
        f: &MembershipFixture,
        org: OrgId,
        name: &str,
        direction: &str,
    ) -> anyhow::Result<CashArticleId> {
        Ok(sqlx::query_scalar(
            "INSERT INTO cash_articles (org_id, name, direction) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(org)
        .bind(name)
        .bind(direction)
        .fetch_one(&f.db.pool)
        .await?)
    }

    /// Выполняет [op] в транзакции, которая фиксируется только при успехе (`attempt` в `FinanceTest`).
    pub async fn attempt<T>(
        &self,
        op: impl AsyncFnOnce(&mut PgConnection) -> Result<T, AppError>,
    ) -> anyhow::Result<Result<T, AppError>> {
        let mut tx = self.f.db.pool.begin().await?;
        let result = op(&mut tx).await;
        if result.is_ok() {
            tx.commit().await?;
        }
        Ok(result)
    }

    /// Продажа услуги клиенту фикстуры на [amount] сотрудником фикстуры.
    pub async fn sale(&self, amount: Money) -> anyhow::Result<SaleId> {
        let id = SaleId::generate();
        let line = SaleLine {
            name: "Service".into(),
            quantity: 1,
            unit_price: amount,
        };
        let ledger = Self::ledger()?;
        self.attempt(async |tx| {
            sales::create(
                &self.f.ctx,
                tx,
                &ledger,
                id,
                self.client,
                Self::today(),
                &[line],
                SaleItemKind::Service,
            )
            .await
        })
        .await??;
        Ok(id)
    }

    /// Оплата [payment] клиента [client] по продаже [sale] сотрудником [ctx] на [`Self::today`].
    pub async fn pay_as(
        &self,
        ctx: &EmployeeCtx,
        sale: Option<SaleId>,
        client: ClientId,
        payment: Payment,
    ) -> anyhow::Result<Result<LedgerTransactionId, AppError>> {
        let ledger = Self::ledger()?;
        self.attempt(async |tx| {
            client_payments::pay(
                ctx,
                tx,
                &ledger,
                sale,
                client,
                &payment,
                Self::today(),
                None,
            )
            .await
        })
        .await
    }

    /// Оплата [payment] клиента фикстуры по продаже [sale] сотрудником фикстуры.
    pub async fn pay(
        &self,
        sale: Option<SaleId>,
        payment: Payment,
    ) -> anyhow::Result<Result<LedgerTransactionId, AppError>> {
        self.pay_as(&self.f.ctx, sale, self.client, payment).await
    }

    /// Видимый аванс клиента фикстуры («клиенту должны»).
    pub async fn advance(&self) -> anyhow::Result<Money> {
        let mut tx = self.f.db.pool.begin().await?;
        let ledger = Self::ledger()?;
        let account = ledger
            .account(&self.f.ctx, &mut tx, LedgerOwner::Advance(self.client))
            .await?;
        Ok(-ledger.balance(&self.f.ctx, &mut tx, account).await?)
    }

    /// Долг клиента фикстуры по продаже [sale].
    pub async fn debt(&self, sale: SaleId) -> anyhow::Result<Money> {
        let mut tx = self.f.db.pool.begin().await?;
        let ledger = Self::ledger()?;
        let owner = LedgerOwner::Receivable {
            sale_id: sale,
            client_id: self.client,
        };
        let account = ledger.account(&self.f.ctx, &mut tx, owner).await?;
        Ok(ledger.balance(&self.f.ctx, &mut tx, account).await?)
    }

    /// Остаток всех касс организации фикстуры (`DbCashAccountBalancesView.total` владельца).
    pub async fn cash_total(&self) -> anyhow::Result<Money> {
        let total: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(p.amount), 0) FROM ledger_postings p
             JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'cash' WHERE a.org_id = $1",
        )
        .bind(self.f.ctx.org_id)
        .fetch_one(&self.f.db.pool)
        .await?;
        Ok(Money::from_db(total, self.f.ctx.currency)?)
    }
}

/// Оплата наличными [amount] в кассу [account].
pub fn cash_payment(account: CashAccountId, amount: Money) -> Payment {
    Payment {
        cash: vec![(account, amount)],
        from_advance: None,
    }
}

/// Оплата с аванса [amount].
pub fn advance_payment(amount: Money) -> Payment {
    Payment {
        cash: Vec::new(),
        from_advance: Some(amount),
    }
}

/// Данные переписки напрямую в базе — аналог Kotlin `MessagingFixture`: клиенты, контакты, интеграции каналов и
/// сырые входящие. Организации создаёт `TestDb::ctx`.
pub struct MessagingFixture<'a> {
    /// Пул базы теста.
    pool: &'a sqlx::PgPool,
}

impl<'a> MessagingFixture<'a> {
    /// Фикстура над базой [pool].
    pub fn new(pool: &'a sqlx::PgPool) -> Self {
        Self { pool }
    }

    /// Конфиг SMS-канала Twilio.
    pub fn twilio() -> ChannelConfig {
        ChannelConfig::TwilioSms {
            account_sid: "sid".into(),
            auth_token: "tok".into(),
            from: "+10000000000".into(),
        }
    }

    /// Конфиг Telegram-бота с токеном [token].
    pub fn telegram(token: &str) -> ChannelConfig {
        ChannelConfig::TelegramBot {
            bot_token: token.into(),
            bot_username: String::new(),
        }
    }

    /// Клиент организации [org_id] с именем [name].
    pub async fn client(&self, org_id: OrgId, name: &str) -> ClientId {
        let id = ClientId::generate();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE'::gender)",
        )
        .bind(id)
        .bind(org_id)
        .bind(name)
        .execute(self.pool)
        .await
        .unwrap_or_else(|err| panic!("клиент фикстуры: {err}"));
        id
    }

    /// Контакт [kind] со значением [value] в конце списка контактов клиента [client_id]; первый своего типа —
    /// основной.
    pub async fn contact(
        &self,
        org_id: OrgId,
        client_id: ClientId,
        kind: ContactType,
        value: &str,
    ) -> ClientContactId {
        let id = ClientContactId::generate();
        let kind = serde_json::to_value(kind)
            .ok()
            .and_then(|it| it.as_str().map(str::to_owned))
            .unwrap_or_default();
        sqlx::query(
            "INSERT INTO client_contacts (id, org_id, client_id, type, value, is_primary, position)
             VALUES ($1, $2, $3, $4, $5,
                     NOT EXISTS (SELECT 1 FROM client_contacts WHERE client_id = $3 AND type = $4),
                     (SELECT count(*) FROM client_contacts WHERE client_id = $3))",
        )
        .bind(id)
        .bind(org_id)
        .bind(client_id)
        .bind(kind)
        .bind(value)
        .execute(self.pool)
        .await
        .unwrap_or_else(|err| panic!("контакт фикстуры: {err}"));
        id
    }

    /// Интеграция «Бот клуба» организации [org_id] с настройками [config].
    pub async fn integration(
        &self,
        org_id: OrgId,
        config: &ChannelConfig,
        enabled: bool,
    ) -> ChannelIntegrationId {
        let id = ChannelIntegrationId::generate();
        sqlx::query(
            "INSERT INTO channel_integrations (id, org_id, name, config, enabled)
             VALUES ($1, $2, 'Бот клуба', $3::jsonb, $4)",
        )
        .bind(id)
        .bind(org_id)
        .bind(config.to_json())
        .bind(enabled)
        .execute(self.pool)
        .await
        .unwrap_or_else(|err| panic!("интеграция фикстуры: {err}"));
        id
    }

    /// Неразобранное входящее [body] с адреса [address] интеграции [integration_id].
    pub async fn receipt(
        &self,
        org_id: OrgId,
        integration_id: ChannelIntegrationId,
        address: &str,
        body: &str,
    ) {
        sqlx::query(
            "INSERT INTO inbound_receipts (id, org_id, integration_id, from_address, body)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(InboundReceiptId::generate())
        .bind(org_id)
        .bind(integration_id)
        .bind(address)
        .bind(body)
        .execute(self.pool)
        .await
        .unwrap_or_else(|err| panic!("входящее фикстуры: {err}"));
    }
}
