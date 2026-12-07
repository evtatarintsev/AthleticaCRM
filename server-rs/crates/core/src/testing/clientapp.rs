//! Фикстура DB-тестов кабинета клиента — аналог Kotlin `ClientAppFixture` и `CabinetAttendanceFixture`: организации
//! с кабинетом, клиенты с телефоном и доступом, аккаунты кабинета, группы, занятия и отметки — прямыми SQL-вставками,
//! чтобы ей пользовались и проекции `read`, которым `domain` недоступен. Организации — в UTC и рублях.
#![allow(clippy::unwrap_used, reason = "тестовая фикстура")]

use jiff::civil::{Date, Time};
use uuid::Uuid;

use super::{TestDb, employee_ctx};
use crate::auth::{ClientAccountCtx, ClientProfileCtx, EmployeeCtx};
use crate::ids::{ClientAppAccountId, ClientAppSessionId, ClientId, GroupId, OrgId, SessionId};
use crate::lang::Lang;
use crate::money::Currency;

/// Номер мамы — аккаунта кабинета в тестах.
pub const MOM: &str = "+7 903 123-45-67";

/// Цифры номера [`MOM`].
pub const MOM_DIGITS: &str = "79031234567";

/// Момент приглашения доступов фикстуры.
pub const INVITED_AT: &str = "2030-01-01T00:00:00Z";

/// Кабинет клиента на своей тестовой базе.
pub struct ClientAppFixture {
    /// Тестовая база.
    pub db: TestDb,
}

impl ClientAppFixture {
    /// Пустая база.
    pub async fn new() -> Self {
        Self {
            db: TestDb::new().await.unwrap(),
        }
    }

    /// Организация [name] в UTC и рублях; [cabinet] — кабинет включён.
    pub async fn org(&self, name: &str, cabinet: bool) -> OrgId {
        let id = OrgId::generate();
        sqlx::query(
            "INSERT INTO organizations (id, name, client_app_enabled, currency, timezone)
             VALUES ($1, $2, $3, 'RUB', 'UTC')",
        )
        .bind(id)
        .bind(name)
        .bind(cabinet)
        .execute(&self.db.pool)
        .await
        .unwrap();
        id
    }

    /// Сотрудник-владелец организации [org_id] (записан в базу) с филиалом контекста.
    pub async fn owner(&self, org_id: OrgId) -> EmployeeCtx {
        let mut ctx = employee_ctx(org_id);
        ctx.employee.is_owner = true;
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
            .bind(ctx.user_id)
            .bind(ctx.user_id.to_string())
            .execute(&self.db.pool)
            .await
            .unwrap();
        self.db.insert_employee(&ctx).await.unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(ctx.branch_id)
            .bind(org_id)
            .execute(&self.db.pool)
            .await
            .unwrap();
        ctx
    }

    /// Клиент [name] организации [org_id] с телефоном [phone] в контактах и доступом в статусе [status]
    /// (`INVITED`, `CONNECTED`, …; `None` — без доступа), приглашённым в [`INVITED_AT`].
    pub async fn client(
        &self,
        org_id: OrgId,
        phone: &str,
        status: Option<&str>,
        name: &str,
    ) -> ClientId {
        let id = ClientId::generate();
        sqlx::query("INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE')")
            .bind(id)
            .bind(org_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
        self.phone(org_id, id, phone).await;
        if let Some(status) = status {
            sqlx::query(
                "INSERT INTO client_app_access (id, org_id, client_id, phone_digits, status, invited_at, status_changed_at)
                 VALUES ($1, $2, $3, normalized_phone($4), $5, $6::timestamptz, $6::timestamptz)",
            )
            .bind(Uuid::now_v7())
            .bind(org_id)
            .bind(id)
            .bind(phone)
            .bind(status)
            .bind(INVITED_AT)
            .execute(&self.db.pool)
            .await
            .unwrap();
        }
        id
    }

    /// Ещё один телефон [phone] в конце контактов клиента [client_id].
    pub async fn phone(&self, org_id: OrgId, client_id: ClientId, phone: &str) {
        sqlx::query(
            "INSERT INTO client_contacts (id, org_id, client_id, type, value, position, is_primary)
             SELECT $1, $2, $3, 'PHONE', $4, count(*), count(*) = 0 FROM client_contacts WHERE client_id = $3",
        )
        .bind(Uuid::now_v7())
        .bind(org_id)
        .bind(client_id)
        .bind(phone)
        .execute(&self.db.pool)
        .await
        .unwrap();
    }

    /// Аккаунт кабинета номера [phone], принявший условия, и его контекст с новым сеансом.
    pub async fn account(&self, phone: &str) -> ClientAccountCtx {
        let id = ClientAppAccountId::generate();
        sqlx::query(
            "INSERT INTO client_app_accounts (id, phone_digits, created_at, terms_accepted_at, terms_version)
             VALUES ($1, normalized_phone($2), now(), now(), 'v1')",
        )
        .bind(id)
        .bind(phone)
        .execute(&self.db.pool)
        .await
        .unwrap();
        ClientAccountCtx {
            account_id: id,
            session_id: ClientAppSessionId::generate(),
            lang: Lang::Ru,
        }
    }

    /// Контекст профиля клиента [client_id] организации [org_id] глазами аккаунта [account] — без проверки
    /// доступа, как подделанный контекст.
    pub fn profile(
        account: &ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
    ) -> ClientProfileCtx {
        ClientProfileCtx {
            account_id: account.account_id,
            session_id: account.session_id,
            org_id,
            client_id,
            currency: Currency::Rub,
            lang: account.lang,
        }
    }

    /// Включённый SMS-канал организации [org_id] для приглашений.
    pub async fn sms(&self, org_id: OrgId) {
        sqlx::query(
            r#"INSERT INTO channel_integrations (id, org_id, name, config, enabled)
               VALUES ($1, $2, 'SMS', '{"type":"sms_aero_sms","email":"sms@example.com","apiKey":"key","sign":"Club"}'::jsonb, true)"#,
        )
        .bind(Uuid::now_v7())
        .bind(org_id)
        .execute(&self.db.pool)
        .await
        .unwrap();
    }

    /// Административная операция на [amount] рублей (например `-500.00`) в журнале баланса организации [org_id].
    pub async fn balance(&self, org_id: OrgId, amount: &str) {
        sqlx::query(
            "INSERT INTO org_balance_journal (org_id, amount, balance_after, operation_type, description)
             VALUES ($1, $2::numeric, $2::numeric,
                     (CASE WHEN $2::numeric > 0 THEN 'admin_credit' ELSE 'admin_debit' END)::org_balance_operation_type,
                     'тест')",
        )
        .bind(org_id)
        .bind(amount)
        .execute(&self.db.pool)
        .await
        .unwrap();
    }

    /// Статус доступа номера [phone] клиента [client_id]; `None` — доступа нет.
    pub async fn status(&self, client_id: ClientId, phone: &str) -> Option<String> {
        sqlx::query_scalar(
            "SELECT status FROM client_app_access WHERE client_id = $1 AND phone_digits = normalized_phone($2)",
        )
        .bind(client_id)
        .bind(phone)
        .fetch_optional(&self.db.pool)
        .await
        .unwrap()
    }

    /// Группа [name] организации [org_id] в своём филиале с залом.
    pub async fn group(&self, org_id: OrgId, name: &str) -> GroupId {
        let id = GroupId::generate();
        sqlx::query(
            "WITH b AS (INSERT INTO branches (id, org_id, name) VALUES ($1, $3, $4) RETURNING id),
                  h AS (INSERT INTO halls (id, org_id, branch_id, name) SELECT $2, $3, id, 'Зал' FROM b)
             INSERT INTO groups (id, org_id, branch_id, name) SELECT $5, $3, id, $4 FROM b",
        )
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .bind(org_id)
        .bind(name)
        .bind(id)
        .execute(&self.db.pool)
        .await
        .unwrap();
        id
    }

    /// Запись клиента [client_id] в группу [group_id] с [since] до [left] (`None` — запись действует).
    pub async fn enroll(
        &self,
        group_id: GroupId,
        client_id: ClientId,
        since: Date,
        left: Option<Date>,
    ) {
        sqlx::query(
            "INSERT INTO enrollments (group_id, client_id, enrolled_at, left_at)
             VALUES ($1, $2, $3::date::timestamptz, $4::date::timestamptz)",
        )
        .bind(group_id)
        .bind(client_id)
        .bind(since.to_string())
        .bind(left.map(|it| it.to_string()))
        .execute(&self.db.pool)
        .await
        .unwrap();
    }

    /// Занятие группы [group_id] на [date] с [start] длиной час в зале группы со статусом [status] (`scheduled`,
    /// `completed`, `cancelled`).
    pub async fn session(
        &self,
        group_id: GroupId,
        date: Date,
        start: Time,
        status: &str,
    ) -> SessionId {
        let id = SessionId::generate();
        sqlx::query(
            "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id, status)
             SELECT $1, g.org_id, g.id, $3::date, $4::time, $4::time + interval '1 hour', h.id, $5::session_status
             FROM groups g JOIN halls h ON h.branch_id = g.branch_id WHERE g.id = $2",
        )
        .bind(id)
        .bind(group_id)
        .bind(date.to_string())
        .bind(start.to_string())
        .bind(status)
        .execute(&self.db.pool)
        .await
        .unwrap();
        id
    }

    /// Строка журнала клиента [client_id] на занятии [session_id] вида [kind] (`regular`, `one_time`) с отметкой
    /// [presence] (`present`, `absent`; `None` — без отметки); возвращает её идентификатор.
    pub async fn mark(
        &self,
        session_id: SessionId,
        client_id: ClientId,
        kind: &str,
        presence: Option<&str>,
    ) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO session_attendance (session_id, client_id, kind, presence)
             VALUES ($1, $2, $3::attendance_kind, $4::attendance_presence) RETURNING id",
        )
        .bind(session_id)
        .bind(client_id)
        .bind(kind)
        .bind(presence)
        .fetch_one(&self.db.pool)
        .await
        .unwrap()
    }
}
