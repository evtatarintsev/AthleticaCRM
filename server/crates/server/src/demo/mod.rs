//! Демо-наполнение организации — аналог `demo/` Kotlin (`DemoData`, `DemoAuth`, `DemoWorld`, `ownerContext`).
//!
//! Симуляция идёт по дням от `today - история` до `today`: клиенты приходят, группы открываются, абонементы
//! продаются и оплачиваются, занятия проводятся с отметками. Решения принимаются по модели в памяти, а
//! записываются доменными операциями с деловой датой текущего дня. Списания по посещениям применит обработчик
//! событий после коммита, закрытие истёкших абонементов — планировщик абонементов; модель предсказывает их итог,
//! поэтому у клиента в каждый момент не больше одного абонемента в сроке.
//!
//! Случайность — [`DemoRandom`], побитовая копия `kotlin.random.Random`: одно зерно, профиль и дата дают в Rust
//! ту же организацию, что в Kotlin (`tests/demo.rs` сверяет с эталоном `kotlin_demo.json`).

mod people;
mod random;
pub mod timestamps;

use athletica_core::auth::{Actor, BranchAccess, EmployeeCtx};
use athletica_core::clock::Clock;
use athletica_core::customfields::{CustomFieldCommon, CustomFieldDefinition, CustomFieldValue};
use athletica_core::enums::{
    AttendanceLabelScope, AttendancePresence, CashAccountKind, CloseMode, ContactType, DayOfWeek,
    DurationUnit, ParticipationKind,
};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    AttendanceLabelId, BranchId, CashAccountId, ClientContactId, ClientId, DisciplineId,
    EmployeeId, GroupId, HallId, LeadSourceId, MembershipId, OrgId, SaleId, SessionId,
    TariffPlanId, TaskId,
};
use athletica_core::lang::Lang;
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::{ClientNoteText, CustomFieldKey, NonBlankName, PositiveInt};
use domain::attendance::{self, AttendanceMark};
use domain::attendance_labels::AttendanceLabel;
use domain::auth::AuthUser;
use domain::branches::Branch;
use domain::business_processes::templates::install_default_process;
use domain::cash_accounts::{self, SaveCashAccount};
use domain::client_contacts::{self, ClientContact};
use domain::client_notes;
use domain::client_payments::{self, Payment};
use domain::clients::{ActiveClient, ClientFields};
use domain::custom_fields;
use domain::disciplines::Discipline;
use domain::employees::{Employee, EmployeeChanges, PermissionSelection};
use domain::enrollments;
use domain::groups::{self, Group, NewSlot};
use domain::halls::Hall;
use domain::lead_sources::{LeadSource, LeadSourceDescription};
use domain::ledger::Ledger;
use domain::memberships::{self, Activation, IssueParams, Membership, MembershipDuration};
use domain::roles::Role;
use domain::schedule_sync;
use domain::sessions;
use domain::tariffs::TariffPlan;
use domain::tasks::{self, TaskFields};
use i18n::auth::{DEMO_ORG_NOT_EMPTY, DEMO_OWNER_NOT_FOUND};
use jiff::civil::{Date, time};
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

pub use random::DemoRandom;

/// Профиль объёма наполнения. Регистрация берёт `Small`; в веб-админке доступны все три.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoProfile {
    /// Небольшая организация: локальная проверка и демо-доступ.
    Small,
    /// Средняя организация: экраны с заметными объёмами.
    Medium,
    /// Крупная организация: пагинация и производительность списков.
    Large,
}

impl DemoProfile {
    /// Клиентов, групп, филиалов (вместе с филиалом регистрации) и месяцев истории.
    fn sizes(self) -> (i32, i32, i32, i32) {
        match self {
            Self::Small => (60, 6, 2, 4),
            Self::Medium => (300, 15, 3, 8),
            Self::Large => (1500, 40, 4, 12),
        }
    }
}

/// Итог наполнения — `DemoSummary`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoSummary {
    /// Число созданных клиентов.
    pub clients: i64,
    /// Число открытых групп.
    pub groups: i64,
    /// Число занятий организации, включая будущие по расписанию.
    pub sessions: i64,
    /// Число оформленных продаж.
    pub sales: i64,
}

/// Регистрация демо-режима (`DemoAuth.signup`): наполняет только что зарегистрированную организацию [user]
/// профилем `small` от имени владельца на языке [lang] на сегодняшнюю дату по часам [clock]. Наполнение идёт в
/// транзакции регистрации [tx]: если оно не удалось, не сохраняется ни организация, ни пользователь, ни письмо.
pub async fn fill_signed_up(
    tx: &mut Transaction<'_, Postgres>,
    user: &AuthUser,
    lang: Lang,
    clock: &dyn Clock,
) -> Result<DemoSummary, AppError> {
    let ctx = owner_ctx(tx, user.org_id, lang).await?;
    let today = domain::org::today(&ctx, tx, clock.now()).await?;
    let mut random = DemoRandom::new(random_seed());
    fill(&ctx, tx, clock, DemoProfile::Small, &mut random, today).await
}

/// Зерно для `Random.Default`: случайные биты UUID v7.
fn random_seed() -> i64 {
    #[allow(clippy::cast_possible_wrap, reason = "нужны только биты")]
    let seed = Uuid::now_v7().as_u64_pair().1 as i64;
    seed
}

/// Контекст владельца организации [org_id] на языке [lang] в её первом филиале (`ownerContext`): от его имени
/// наполнение пишет аудит, отметки и оплаты. Нет владельца с учётной записью — `DEMO_OWNER_NOT_FOUND`.
pub async fn owner_ctx(
    tx: &mut PgConnection,
    org_id: OrgId,
    lang: Lang,
) -> Result<EmployeeCtx, AppError> {
    let not_found = || AppError::domain("DEMO_OWNER_NOT_FOUND", DEMO_OWNER_NOT_FOUND.get(lang));
    let owner: Option<(EmployeeId, athletica_core::ids::UserId, String)> = sqlx::query_as(
        "SELECT e.id, e.user_id, u.login FROM employees e JOIN users u ON u.id = e.user_id
         WHERE e.org_id = $1 AND e.is_owner ORDER BY e.joined_at, e.id LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (employee_id, user_id, login) = owner.ok_or_else(not_found)?;
    let branch_id: Option<BranchId> = sqlx::query_scalar(
        "SELECT id FROM branches WHERE org_id = $1 ORDER BY created_at, id LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let branch_id = branch_id.ok_or_else(not_found)?;
    let system = domain::org::system_ctx(tx, org_id).await?;
    let employee = crate::auth::employee_actor(tx, org_id, employee_id)
        .await?
        .ok_or_else(not_found)?;
    Ok(EmployeeCtx {
        lang,
        org_id,
        currency: system.currency,
        user_id,
        branch_id,
        username: login,
        client_ip: None,
        employee,
        session_id: None,
    })
}

/// Наполняет пустую организацию контекста [ctx] (контекст её владельца) историей профиля [profile], которая
/// заканчивается днём [today]; случайность — из [random], «сейчас» доменных операций — из [clock]. Уже
/// заполненная организация отклоняется `DEMO_ORG_NOT_EMPTY` до первой записи (`DemoData.fill`).
pub async fn fill(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    clock: &dyn Clock,
    profile: DemoProfile,
    random: &mut DemoRandom,
    today: Date,
) -> Result<DemoSummary, AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('demo_data'), hashtext($1::text))")
        .bind(ctx.org_id)
        .execute(&mut **tx)
        .await?;
    ensure_empty(ctx, tx).await?;
    install_default_process(ctx, tx, clock.now()).await?;
    let (clients, groups, branches, months) = profile.sizes();
    let start = today.saturating_sub(months.months());
    let mut run = Run {
        ctx,
        clock,
        random,
        clients,
        groups,
        branches,
        today,
        start,
        arrivals: Vec::new(),
        lead_source_ids: Vec::new(),
        world: World::default(),
        open_journal_left: false,
    };
    run.arrivals = run.plan_arrivals()?;
    run.set_up(tx).await?;
    let mut day = start;
    while day <= today {
        run.simulate(tx, day).await?;
        day = plus(day, 1);
    }
    let sessions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sessions WHERE org_id = $1 AND date >= $2 AND date <= $3",
    )
    .bind(ctx.org_id)
    .bind(start.to_sqlx())
    .bind(today.saturating_add(1.year()).to_sqlx())
    .fetch_one(&mut **tx)
    .await?;
    let world = &run.world;
    Ok(DemoSummary {
        clients: count(world.clients.len()),
        groups: count(world.groups.iter().filter(|it| it.opened).count()),
        sessions,
        sales: world.sales,
    })
}

/// Отклоняет организацию, в которой есть что-то сверх созданного регистрацией: клиенты, группы, дисциплины,
/// тарифы, кассы, кастомные поля, второй филиал или зал, источник клиентов или метка с названием из наполнения.
/// Иначе наполнение упало бы посередине на уникальности названий или перезаписало бы настройки организации.
async fn ensure_empty(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
    let busy: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM clients WHERE org_id = $1)
             OR EXISTS (SELECT 1 FROM groups WHERE org_id = $1)
             OR EXISTS (SELECT 1 FROM disciplines WHERE org_id = $1)
             OR EXISTS (SELECT 1 FROM subscription_tariffs WHERE org_id = $1)
             OR EXISTS (SELECT 1 FROM cash_accounts WHERE org_id = $1)
             OR EXISTS (SELECT 1 FROM custom_field_definitions WHERE org_id = $1)
             OR (SELECT count(*) FROM branches WHERE org_id = $1) > 1
             OR (SELECT count(*) FROM halls WHERE org_id = $1) > 1
             OR EXISTS (SELECT 1 FROM lead_sources WHERE org_id = $1 AND name = $2)
             OR EXISTS (SELECT 1 FROM attendance_labels
                         WHERE org_id = $1 AND lower(name) IN (lower($3), lower($4)))",
    )
    .bind(ctx.org_id)
    .bind(PARTNER_LEAD_SOURCE)
    .bind(FREEZE_LABEL)
    .bind(ABSENT_LABEL)
    .fetch_one(tx)
    .await?;
    athletica_core::ensure!(
        !busy,
        "DEMO_ORG_NOT_EMPTY",
        DEMO_ORG_NOT_EMPTY.get(ctx.lang)
    );
    Ok(())
}

/// Модель организации в памяти (`DemoWorld`), по которой симуляция принимает решения.
#[derive(Default)]
struct World {
    /// Филиалы с их залами и тренерами.
    branches: Vec<DemoBranch>,
    /// Группы в порядке открытия.
    groups: Vec<DemoGroup>,
    /// Клиенты в порядке появления.
    clients: Vec<DemoClient>,
    /// Тарифы, из которых продаются абонементы.
    tariffs: Vec<DemoTariff>,
    /// Кассы для приёма оплат.
    cash_accounts: Vec<CashAccountId>,
    /// Метки «не пришёл» без метки заморозки.
    absent_labels: Vec<AttendanceLabelId>,
    /// Метки «пришёл».
    present_labels: Vec<AttendanceLabelId>,
    /// Метка отсутствия на время заморозки.
    freeze_label: Option<AttendanceLabelId>,
    /// Запланированные оплаты, ещё не принятые.
    payments: Vec<DemoPayment>,
    /// Задачи и день, в который их закроют.
    tasks: Vec<(TaskId, Option<Date>)>,
    /// Сотрудники, которым назначаются задачи.
    task_assignees: Vec<EmployeeId>,
    /// Число оформленных продаж.
    sales: i64,
}

impl World {
    /// Группа по идентификатору.
    fn group(&self, id: GroupId) -> Result<&DemoGroup, AppError> {
        self.groups
            .iter()
            .find(|it| it.id == id)
            .ok_or_else(|| internal(format!("группа {id} не из наполнения")))
    }

    /// Номер клиента [id] в модели.
    fn client(&self, id: ClientId) -> Result<usize, AppError> {
        self.clients
            .iter()
            .position(|it| it.id == id)
            .ok_or_else(|| internal(format!("клиент {id} не из наполнения")))
    }
}

/// Филиал: залы и тренеры с доступом к нему.
struct DemoBranch {
    /// Идентификатор филиала.
    id: BranchId,
    /// Залы филиала.
    halls: Vec<HallId>,
    /// Тренеры филиала.
    trainers: Vec<EmployeeId>,
}

/// Группа: открывается в день [`DemoGroup::opens_on`] с расписанием.
struct DemoGroup {
    /// Идентификатор группы.
    id: GroupId,
    /// Уникальное название.
    name: String,
    /// Филиал группы.
    branch_id: BranchId,
    /// Дисциплина группы.
    discipline_id: DisciplineId,
    /// День открытия.
    opens_on: Date,
    /// Правила расписания.
    slots: Vec<NewSlot>,
    /// Тренер группы.
    trainer: EmployeeId,
    /// Открыта ли группа к этому дню симуляции.
    opened: bool,
}

/// Тариф: занятий (`None` — безлимит) на срок по цене.
struct DemoTariff {
    /// Идентификатор тарифа.
    id: TariffPlanId,
    /// Название тарифа и абонемента.
    name: &'static str,
    /// Количество занятий; `None` — безлимит.
    sessions: Option<i32>,
    /// Длина срока.
    duration: i32,
    /// Единица срока.
    unit: DurationUnit,
    /// Цена.
    price: Money,
    /// Режим закрытия абонемента.
    close_mode: CloseMode,
}

/// Как клиент оплачивает продажи (`PaymentHabit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Habit {
    /// Сразу и полностью.
    Full,
    /// Половину сразу, остальное позже.
    Parts,
    /// Полностью, но через несколько дней.
    Late,
    /// Не платит: должник.
    Never,
    /// Первую продажу оплачивает с запасом — остаётся аванс.
    Advance,
}

/// Клиент модели (`DemoClient`).
struct DemoClient {
    /// Идентификатор клиента.
    id: ClientId,
    /// Порядковый номер появления.
    index: i32,
    /// Филиал, в котором занимается клиент.
    branch_id: BranchId,
    /// Вероятность прийти на занятие.
    attendance: f64,
    /// Привычка оплаты.
    habit: Habit,
    /// Предпочитаемый тариф после пробного — номер в [`World::tariffs`].
    tariff: usize,
    /// День ухода; `None` — клиент не уходит.
    churn_on: Option<Date>,
    /// Группы, в которых клиент сейчас состоит.
    groups: Vec<GroupId>,
    /// Текущий абонемент.
    membership: Option<DemoMembership>,
    /// День следующей покупки.
    buy_on: Option<Date>,
    /// Число купленных абонементов.
    purchases: i32,
}

impl DemoClient {
    /// Ушёл ли клиент к дню [day].
    fn churned_by(&self, day: Date) -> bool {
        self.churn_on.is_some_and(|it| day >= it)
    }
}

/// Абонемент модели с остатком (`None` — безлимит); даты — `None`, пока абонемент не активирован.
struct DemoMembership {
    /// Идентификатор абонемента.
    id: MembershipId,
    /// Группы абонемента.
    groups: Vec<GroupId>,
    /// Дата начала.
    start: Option<Date>,
    /// Дата окончания.
    end: Option<Date>,
    /// Остаток занятий.
    remaining: Option<i32>,
    /// Период заморозки.
    freeze: Option<(Date, Date)>,
}

impl DemoMembership {
    /// Можно ли списать с абонемента занятие группы [group_id] дня [day].
    fn usable(&self, group_id: GroupId, day: Date) -> bool {
        let (Some(from), Some(to)) = (self.start, self.end) else {
            return false;
        };
        self.groups.contains(&group_id)
            && from <= day
            && day <= to
            && self.remaining.unwrap_or(1) > 0
            && !self.frozen_on(day)
    }

    /// Заморожен ли абонемент в день [day].
    fn frozen_on(&self, day: Date) -> bool {
        self.freeze
            .is_some_and(|(from, to)| from <= day && day <= to)
    }

    /// Закончился ли абонемент к дню [day]: исчерпан или истёк.
    fn over_by(&self, day: Date) -> bool {
        self.start.is_some() && (self.remaining == Some(0) || self.end.is_some_and(|it| day > it))
    }
}

/// Оплата продажи клиентом в заданный день.
struct DemoPayment {
    /// День оплаты.
    day: Date,
    /// Оплачиваемая продажа.
    sale_id: SaleId,
    /// Клиент.
    client_id: ClientId,
    /// Сумма оплаты.
    amount: Money,
}

/// Один прогон наполнения: состояние модели и шаги одного дня.
struct Run<'a> {
    /// Контекст владельца.
    ctx: &'a EmployeeCtx,
    /// Часы доменных операций.
    clock: &'a dyn Clock,
    /// Источник случайности.
    random: &'a mut DemoRandom,
    /// Число клиентов профиля.
    clients: i32,
    /// Число групп профиля.
    groups: i32,
    /// Число филиалов профиля.
    branches: i32,
    /// Последний день истории.
    today: Date,
    /// Первый день истории.
    start: Date,
    /// Дни появления клиентов по порядку; последний клиент приходит сегодня.
    arrivals: Vec<Date>,
    /// Источники клиентов организации.
    lead_source_ids: Vec<LeadSourceId>,
    /// Модель организации.
    world: World,
    /// Оставлен ли уже хотя бы один открытый журнал среди последних дней.
    open_journal_left: bool,
}

impl Run<'_> {
    /// «Сейчас» доменной операции.
    fn now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Контекст владельца в филиале [branch_id].
    fn in_branch(&self, branch_id: BranchId) -> EmployeeCtx {
        EmployeeCtx {
            branch_id,
            ..self.ctx.clone()
        }
    }

    /// Сумма [major] в основных единицах валюты организации.
    fn money(&self, major: i64) -> Money {
        let currency = self.ctx.currency;
        Money::new(major * 10_i64.pow(currency.fraction_digits()), currency)
    }

    /// Дни появления клиентов (`arrivals`): первая четверть (не меньше [`FORCED_CLIENTS`]) — в первый день.
    fn plan_arrivals(&mut self) -> Result<Vec<Date>, AppError> {
        let span = days_until(self.start, self.today);
        let mut days = (0..self.clients)
            .map(|index| {
                if index < FORCED_CLIENTS.max(self.clients / 4) {
                    Ok(self.start)
                } else {
                    Ok(plus(self.start, self.random.next_below(span + 1)?))
                }
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        days.sort();
        days.pop();
        days.push(self.today);
        Ok(days)
    }

    /// Справочники и структура до цикла по дням: филиалы и залы, роли и сотрудники, дисциплины, источники
    /// клиентов, кастомные поля, тарифы, метки, кассы и план групп.
    async fn set_up(&mut self, tx: &mut PgConnection) -> Result<(), AppError> {
        let ctx = self.ctx;
        let trainer_role = role(ctx, tx, "Тренер", &[]).await?;
        let admin_role = role(
            ctx,
            tx,
            "Администратор",
            &[
                UserPermission::CanViewClientBalance,
                UserPermission::CanAcceptPayments,
                UserPermission::CanManageTasks,
            ],
        )
        .await?;
        let manager_role = role(
            ctx,
            tx,
            "Менеджер",
            &[
                UserPermission::CanViewClientBalance,
                UserPermission::CanAcceptPayments,
                UserPermission::CanViewFinance,
                UserPermission::CanViewReports,
                UserPermission::CanViewAllTasks,
                UserPermission::CanManageTasks,
            ],
        )
        .await?;
        let mut branch_ids = vec![ctx.branch_id];
        for name in BRANCH_NAMES.iter().take(usize_of(self.branches - 1)) {
            let branch = Branch::new(BranchId::generate(), name_of(name)?);
            branch.save(ctx, tx).await?;
            branch_ids.push(branch.id());
        }
        let trainers_per_branch = 2.max(self.groups / self.branches / 2 + 1);
        for branch_id in branch_ids {
            let branch_ctx = self.in_branch(branch_id);
            for name in HALL_NAMES {
                Hall::new(HallId::generate(), name_of(name)?)
                    .save(&branch_ctx, tx)
                    .await?;
            }
            let halls: Vec<HallId> = sqlx::query_scalar(
                "SELECT id FROM halls WHERE org_id = $1 AND branch_id = $2 ORDER BY name",
            )
            .bind(ctx.org_id)
            .bind(branch_id)
            .fetch_all(&mut *tx)
            .await?;
            let mut trainers = Vec::new();
            for _ in 0..trainers_per_branch {
                let access = BranchAccess::Selected(vec![branch_id]);
                trainers.push(self.employee(tx, trainer_role, access).await?);
            }
            let access = BranchAccess::Selected(vec![branch_id]);
            let admin = self.employee(tx, admin_role, access).await?;
            self.world.task_assignees.push(admin);
            self.world.branches.push(DemoBranch {
                id: branch_id,
                halls,
                trainers,
            });
        }
        let manager = self.employee(tx, manager_role, BranchAccess::All).await?;
        self.world.task_assignees.push(manager);

        let take = usize_of(self.groups / 3 + 3).min(DISCIPLINES.len());
        let mut disciplines = Vec::new();
        for name in &DISCIPLINES[..take] {
            let discipline = Discipline::new(DisciplineId::generate(), name_of(name)?);
            discipline.save(ctx, tx).await?;
            disciplines.push((discipline.id(), *name));
        }
        self.lead_source_ids =
            sqlx::query_scalar("SELECT id FROM lead_sources WHERE org_id = $1 ORDER BY name")
                .bind(ctx.org_id)
                .fetch_all(&mut *tx)
                .await?;
        let partner = LeadSource::new(
            LeadSourceId::generate(),
            name_of(PARTNER_LEAD_SOURCE)?,
            LeadSourceDescription::parse("", ctx.lang)?,
        );
        partner.save(ctx, tx).await?;
        self.lead_source_ids.push(partner.id());
        custom_fields::save_all(ctx, tx, CLIENT_FIELDS, &client_fields()?).await?;
        let tariffs = [
            (
                "Пробное занятие",
                Some(1),
                7,
                DurationUnit::Days,
                500,
                CloseMode::OnLastSession,
            ),
            (
                "8 занятий",
                Some(8),
                1,
                DurationUnit::Months,
                4000,
                CloseMode::OnLastSession,
            ),
            (
                "12 занятий",
                Some(12),
                1,
                DurationUnit::Months,
                5400,
                CloseMode::OnLastSession,
            ),
            (
                "Безлимит на месяц",
                None,
                1,
                DurationUnit::Months,
                6500,
                CloseMode::Manual,
            ),
        ];
        for (name, sessions, duration, unit, price, close_mode) in tariffs {
            let tariff = DemoTariff {
                id: TariffPlanId::generate(),
                name,
                sessions,
                duration,
                unit,
                price: self.money(price),
                close_mode,
            };
            TariffPlan::new(
                tariff.id,
                name_of(name)?,
                sessions.map(PositiveInt::try_from).transpose()?,
                PositiveInt::try_from(duration)?,
                unit,
                tariff.price,
            )
            .save(ctx, tx)
            .await?;
            self.world.tariffs.push(tariff);
        }

        let freeze = self
            .label(tx, FREEZE_LABEL, AttendanceLabelScope::Absent)
            .await?;
        self.world.freeze_label = Some(freeze);
        let labels: Vec<(AttendanceLabelId, AttendanceLabelScope)> = sqlx::query_as(
            "SELECT id, scope FROM attendance_labels
             WHERE org_id = $1 AND archived_at IS NULL ORDER BY position, name",
        )
        .bind(ctx.org_id)
        .fetch_all(&mut *tx)
        .await?;
        for (id, scope) in labels {
            match scope {
                AttendanceLabelScope::Present => self.world.present_labels.push(id),
                AttendanceLabelScope::Absent if id != freeze => self.world.absent_labels.push(id),
                AttendanceLabelScope::Absent | AttendanceLabelScope::Any => {}
            }
        }
        if self.world.absent_labels.is_empty() {
            let absent = self
                .label(tx, ABSENT_LABEL, AttendanceLabelScope::Absent)
                .await?;
            self.world.absent_labels.push(absent);
        }
        for (name, kind) in [
            ("Касса", CashAccountKind::Cash),
            ("Эквайринг", CashAccountKind::Acquiring),
        ] {
            let id = CashAccountId::generate();
            let account = SaveCashAccount {
                id,
                name: name.to_owned(),
                kind,
                branch_id: None,
                opening_balance: None,
                opening_on: None,
            };
            cash_accounts::save(ctx, tx, &Ledger::new(self.now()), &account).await?;
            self.world.cash_accounts.push(id);
        }
        self.plan_groups(&disciplines)
    }

    /// Создаёт метку посещаемости [name] применимости [scope].
    async fn label(
        &self,
        tx: &mut PgConnection,
        name: &str,
        scope: AttendanceLabelScope,
    ) -> Result<AttendanceLabelId, AppError> {
        let label =
            AttendanceLabel::new(self.ctx, tx, AttendanceLabelId::generate(), name, scope).await?;
        label.save(self.ctx, tx, self.now()).await?;
        Ok(label.id())
    }

    /// Создаёт сотрудника без учётной записи с ролью [role] и доступом [access].
    async fn employee(
        &mut self,
        tx: &mut PgConnection,
        role: Uuid,
        access: BranchAccess,
    ) -> Result<EmployeeId, AppError> {
        let person = self.random.person()?;
        let phone = self.random.phone()?;
        let email = self.random.email(&person)?;
        let changes = EmployeeChanges {
            name: name_of(&person.name)?,
            phone_no: Some(phone),
            email: Some(email),
            avatar_id: None,
            permissions: PermissionSelection {
                role_ids: vec![role],
                ..PermissionSelection::default()
            },
            branches: access,
        };
        let employee =
            Employee::create(self.ctx, tx, EmployeeId::generate(), changes, self.now()).await?;
        Ok(employee.id())
    }

    /// Шаги одного дня [day] в порядке, в котором их выполнила бы организация.
    async fn simulate(
        &mut self,
        tx: &mut Transaction<'_, Postgres>,
        day: Date,
    ) -> Result<(), AppError> {
        self.open_groups(tx, day).await?;
        schedule_sync::sync(self.ctx.org_id, tx, day).await?;
        self.arrive(tx, day).await?;
        self.churn(tx, day).await?;
        timestamps::shift(self.ctx, tx, day).await?;
        self.plan_renewals(day)?;
        self.freeze(tx, day).await?;
        self.sell(tx, day).await?;
        self.collect(tx, day).await?;
        self.hold(tx, day).await?;
        self.work(tx, day).await?;
        timestamps::shift(self.ctx, tx, day).await
    }

    /// Планирует группы: половина открыта с первого дня, остальные — в первые две трети истории.
    fn plan_groups(&mut self, disciplines: &[(DisciplineId, &str)]) -> Result<(), AppError> {
        let names: Vec<(DisciplineId, String)> = disciplines
            .iter()
            .flat_map(|(id, name)| {
                GROUP_LEVELS
                    .iter()
                    .map(move |level| (*id, format!("{name} · {level}")))
            })
            .collect();
        let names = self.random.shuffled(&names);
        let later_days = 0.max(days_until(self.start, self.today) * 2 / 3 - 7);
        for (index, (discipline_id, name)) in
            names.into_iter().take(usize_of(self.groups)).enumerate()
        {
            let index = i32::try_from(index).unwrap_or(i32::MAX);
            let branch = &self.world.branches[usize_of(index) % self.world.branches.len()];
            let opens_on = if index < (self.groups + 1) / 2 || later_days == 0 {
                self.start
            } else {
                plus(self.start, 7 + self.random.next_below(later_days)?)
            };
            let pattern = if index == 0 {
                self.today_pattern()
            } else {
                self.random.pick(&SLOT_PATTERNS)?.to_vec()
            };
            let hour = *self.random.pick(&START_HOURS)?;
            let minutes = *self.random.pick(&[60, 90])?;
            let start_at = time(hour, 0, 0, 0);
            let end_at = time(
                i8::try_from((i32::from(hour) * 60 + minutes) / 60).unwrap_or_default(),
                i8::try_from(minutes % 60).unwrap_or_default(),
                0,
                0,
            );
            let hall_id = *self.random.pick(&branch.halls)?;
            let trainer = *self.random.pick(&branch.trainers)?;
            let slots = pattern
                .into_iter()
                .map(|day_of_week| NewSlot {
                    day_of_week,
                    start_at,
                    end_at,
                    hall_id,
                })
                .collect();
            self.world.groups.push(DemoGroup {
                id: GroupId::generate(),
                name,
                branch_id: branch.id,
                discipline_id,
                opens_on,
                slots,
                trainer,
                opened: false,
            });
        }
        Ok(())
    }

    /// Расписание первой группы: включает день недели «сегодня», чтобы на сегодня были занятия.
    fn today_pattern(&self) -> Vec<DayOfWeek> {
        let today =
            usize::try_from(self.today.weekday().to_monday_zero_offset()).unwrap_or_default();
        vec![DAYS[today], DAYS[(today + 2) % 7]]
    }

    /// Открывает группы дня [day]: создание, расписание с этого дня и запись «клиента всех групп».
    async fn open_groups(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        for position in 0..self.world.groups.len() {
            let group = &self.world.groups[position];
            if group.opens_on != day {
                continue;
            }
            let (id, branch_id) = (group.id, group.branch_id);
            let ctx = self.in_branch(branch_id);
            Group::create(
                &ctx,
                tx,
                id,
                name_of(&group.name)?,
                vec![group.discipline_id],
                &[group.trainer],
                true,
            )
            .await?;
            let slots = group.slots.clone();
            groups::set_schedule(&ctx, tx, id, Some(day), &slots, day, self.now()).await?;
            self.world.groups[position].opened = true;
            let everywhere = self
                .world
                .clients
                .iter()
                .position(|it| it.index == ALL_GROUPS_CLIENT && it.branch_id == branch_id);
            if let Some(client) = everywhere {
                self.enroll(tx, client, id).await?;
            }
        }
        Ok(())
    }

    /// Новые клиенты дня [day] с контактами, заметками и кастомными полями; часть записывается в группы.
    async fn arrive(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        let arriving: Vec<i32> = (0..self.clients)
            .filter(|it| self.arrivals[usize_of(*it)] == day)
            .collect();
        for index in arriving {
            let open_branches: Vec<BranchId> = self
                .world
                .branches
                .iter()
                .filter(|branch| {
                    self.world
                        .groups
                        .iter()
                        .any(|it| it.opened && it.branch_id == branch.id)
                })
                .map(|it| it.id)
                .collect();
            let branch_id = if index == ALL_GROUPS_CLIENT {
                self.world.branches[0].id
            } else {
                *self.random.pick(&open_branches)?
            };
            let person = self.random.person()?;
            let kid = self.random.next_bool();
            let mut fields = vec![
                CustomFieldValue::Select {
                    field_key: key(LEVEL_FIELD)?,
                    value: (*self.random.pick(&LEVELS)?).to_owned(),
                },
                CustomFieldValue::Bool {
                    field_key: key(MEDICAL_FIELD)?,
                    value: self.random.next_double() < 0.7,
                },
            ];
            if kid {
                fields.push(CustomFieldValue::Text {
                    field_key: key(PARENT_FIELD)?,
                    value: self.random.person()?.name,
                });
            }
            let birthday = if kid {
                self.random.birthday(day, 6, 16)?
            } else {
                self.random.birthday(day, 18, 55)?
            };
            let lead_source_id = *self.random.pick(&self.lead_source_ids)?;
            let client = ActiveClient::create(
                self.ctx,
                tx,
                ClientId::generate(),
                ClientFields {
                    name: name_of(&person.name)?,
                    avatar_id: None,
                    birthday: Some(birthday),
                    gender: person.gender,
                    lead_source_id: Some(lead_source_id),
                    custom_fields: fields,
                },
            )
            .await?;
            let mut contacts = vec![contact(ContactType::Phone, self.random.phone()?)];
            if self.random.next_bool() {
                contacts.push(contact(ContactType::Email, self.random.email(&person)?));
            }
            client_contacts::replace(self.ctx, tx, &client, contacts, self.now()).await?;
            if self.random.next_double() < 0.3 {
                let text = ClientNoteText::try_from(self.random.note()?.to_owned())?;
                client_notes::add(self.ctx, tx, client.data().id, &text, self.now()).await?;
            }
            let attendance = 0.6 + self.random.next_double() * 0.35;
            let habit = self.habit(index);
            let tariff = 1 + usize_of(
                self.random
                    .next_below(count_i32(self.world.tariffs.len() - 1))?,
            );
            let churn_on = self.churn_day(index, day)?;
            self.world.clients.push(DemoClient {
                id: client.data().id,
                index,
                branch_id,
                attendance,
                habit,
                tariff,
                churn_on,
                groups: Vec::new(),
                membership: None,
                buy_on: None,
                purchases: 0,
            });
            let lead = index == LEAD_CLIENT
                || (index >= FORCED_CLIENTS
                    && index != self.clients - 1
                    && self.random.next_double() < 0.08);
            if lead {
                continue;
            }
            let branch_groups: Vec<GroupId> = self
                .world
                .groups
                .iter()
                .filter(|it| it.opened && it.branch_id == branch_id)
                .map(|it| it.id)
                .collect();
            let joined = if index == ALL_GROUPS_CLIENT {
                branch_groups
            } else {
                let shuffled = self.random.shuffled(&branch_groups);
                let take = if self.random.next_double() < 0.25 {
                    2
                } else {
                    1
                };
                shuffled.into_iter().take(take).collect()
            };
            let client = self.world.clients.len() - 1;
            for group_id in joined {
                self.enroll(tx, client, group_id).await?;
            }
            self.world.clients[client].buy_on = Some(day);
        }
        Ok(())
    }

    /// Привычка оплаты клиента с номером [index]; первые клиенты гарантируют каждую привычку.
    fn habit(&mut self, index: i32) -> Habit {
        match index {
            ADVANCE_CLIENT => Habit::Advance,
            NEVER_CLIENT => Habit::Never,
            PARTS_CLIENT => Habit::Parts,
            LATE_CLIENT => Habit::Late,
            0..FORCED_CLIENTS => Habit::Full,
            _ => {
                let roll = self.random.next_double();
                if roll < 0.55 {
                    Habit::Full
                } else if roll < 0.7 {
                    Habit::Parts
                } else if roll < 0.85 {
                    Habit::Late
                } else if roll < 0.95 {
                    Habit::Never
                } else {
                    Habit::Advance
                }
            }
        }
    }

    /// День ухода клиента с номером [index], пришедшего в день [arrival]: уходят клиенты из первой трети
    /// истории, не раньше чем через пять недель после прихода и не позже чем за полтора месяца до сегодня.
    fn churn_day(&mut self, index: i32, arrival: Date) -> Result<Option<Date>, AppError> {
        let from = plus(arrival, 35);
        let to = plus(self.today, -45);
        let early = days_until(self.start, arrival) <= days_until(self.start, self.today) / 3;
        let leaves = index == CHURN_CLIENT
            || (index >= FORCED_CLIENTS && early && self.random.next_double() < 0.15);
        if leaves && from < to {
            Ok(Some(plus(
                from,
                self.random.next_below(days_until(from, to))?,
            )))
        } else {
            Ok(None)
        }
    }

    /// Записывает клиента номер [client] в группу [group_id].
    async fn enroll(
        &mut self,
        tx: &mut PgConnection,
        client: usize,
        group_id: GroupId,
    ) -> Result<(), AppError> {
        let client_id = self.world.clients[client].id;
        enrollments::add(self.ctx, tx, group_id, &[client_id], self.now()).await?;
        self.world.clients[client].groups.push(group_id);
        Ok(())
    }

    /// Уход клиентов в день [day]: выход из всех групп.
    async fn churn(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        for position in 0..self.world.clients.len() {
            if self.world.clients[position].churn_on != Some(day) {
                continue;
            }
            let client_id = self.world.clients[position].id;
            let groups = std::mem::take(&mut self.world.clients[position].groups);
            for group_id in groups {
                enrollments::remove(self.ctx, tx, group_id, &[client_id], self.now()).await?;
            }
            self.world.clients[position].buy_on = None;
        }
        Ok(())
    }

    /// Планирует продление тем, чей абонемент исчерпан или истёк, через 0–3 дня.
    fn plan_renewals(&mut self, day: Date) -> Result<(), AppError> {
        for position in 0..self.world.clients.len() {
            let client = &self.world.clients[position];
            let renews = client.buy_on.is_none()
                && !client.groups.is_empty()
                && !client.churned_by(day)
                && client.membership.as_ref().is_some_and(|it| it.over_by(day));
            if renews {
                self.world.clients[position].buy_on = Some(plus(day, self.random.next_below(4)?));
            }
        }
        Ok(())
    }

    /// Заморозки дня [day]: изредка у действующих абонементов; за три дня до сегодня — обязательно, если иначе
    /// на сегодня не будет замороженного абонемента.
    async fn freeze(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        let candidates: Vec<usize> = (0..self.world.clients.len())
            .filter(|position| {
                let client = &self.world.clients[*position];
                let Some(membership) = &client.membership else {
                    return false;
                };
                let Some(first) = client.groups.first() else {
                    return false;
                };
                client.churn_on.is_none()
                    && membership.freeze.is_none()
                    && membership.usable(*first, day)
            })
            .collect();
        let today = self.today;
        let forced = day == plus(today, -3)
            && !self
                .world
                .clients
                .iter()
                .any(|it| it.membership.as_ref().is_some_and(|m| m.frozen_on(today)));
        for (position, client) in candidates.into_iter().enumerate() {
            if !((forced && position == 0) || self.random.next_double() < 0.004) {
                continue;
            }
            let end = plus(day, 7 + self.random.next_below(8)? - 1);
            let reason = *self.random.pick(&FREEZE_REASONS)?;
            let Some(membership) = self.world.clients[client].membership.as_mut() else {
                continue;
            };
            let actor = Actor::Employee(self.ctx);
            let frozen = memberships::by_id(actor, tx, membership.id)
                .await?
                .freeze_manually(actor, tx, day, end, reason, day)
                .await?;
            membership.freeze = Some((day, end));
            membership.end = Some(frozen.end_date);
        }
        Ok(())
    }

    /// Продажи дня [day] тем, кому запланирована покупка; сегодняшние — с активацией по первому посещению.
    async fn sell(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        let buyers: Vec<usize> = (0..self.world.clients.len())
            .filter(|position| {
                let client = &self.world.clients[*position];
                client.buy_on.is_some_and(|it| it <= day)
                    && !client.groups.is_empty()
                    && !client.churned_by(day)
            })
            .collect();
        for position in buyers {
            self.world.clients[position].buy_on = None;
            let first = self.world.clients[position].purchases == 0;
            let tariff = if first && self.random.next_double() < 0.35 {
                0
            } else {
                self.world.clients[position].tariff
            };
            let activation = if day == self.today {
                Activation::OnFirstVisit(Some(plus(self.today, 14)))
            } else {
                Activation::Immediate
            };
            let sale_id = SaleId::generate();
            let client = &self.world.clients[position];
            let group_ids = client.groups.clone();
            let tariff = &self.world.tariffs[tariff];
            let params = IssueParams {
                id: MembershipId::generate(),
                client_id: client.id,
                tariff_plan_id: Some(tariff.id),
                name: tariff.name.to_owned(),
                sessions: tariff.sessions.map(PositiveInt::try_from).transpose()?,
                group_ids: group_ids.clone(),
                duration: MembershipDuration {
                    value: tariff.duration,
                    unit: tariff.unit,
                },
                price: tariff.price,
                activation,
                close_mode: tariff.close_mode,
                issued_on: day,
            };
            let (price, sessions) = (tariff.price, tariff.sessions);
            let issued =
                memberships::issue(self.ctx, tx, &Ledger::new(self.now()), params, sale_id).await?;
            let (id, start, end) = match &issued {
                Membership::Active(it) => (it.terms.id, Some(it.start_date), Some(it.end_date)),
                other => (other.terms().id, None, None),
            };
            self.world.clients[position].membership = Some(DemoMembership {
                id,
                groups: group_ids,
                start,
                end,
                remaining: sessions,
                freeze: None,
            });
            self.schedule_payments(position, sale_id, price, day)?;
            self.world.clients[position].purchases += 1;
            self.world.sales += 1;
        }
        Ok(())
    }

    /// Планирует оплаты продажи [sale_id] на [price] по привычке клиента номер [position].
    fn schedule_payments(
        &mut self,
        position: usize,
        sale_id: SaleId,
        price: Money,
        day: Date,
    ) -> Result<(), AppError> {
        let client = &self.world.clients[position];
        let (client_id, habit, first) = (client.id, client.habit, client.purchases == 0);
        let half = Money::new(price.minor_units / 2, price.currency);
        let payment = |day: Date, amount: Money| DemoPayment {
            day,
            sale_id,
            client_id,
            amount,
        };
        match habit {
            Habit::Full => self.world.payments.push(payment(day, price)),
            Habit::Advance => {
                let amount = if first {
                    price + self.money(1000)
                } else {
                    price
                };
                self.world.payments.push(payment(day, amount));
            }
            Habit::Late => {
                let later = plus(day, 3 + self.random.next_below(15)?);
                self.world.payments.push(payment(later, price));
            }
            Habit::Parts => {
                self.world.payments.push(payment(day, half));
                let later = plus(day, 5 + self.random.next_below(15)?);
                self.world.payments.push(payment(later, price - half));
            }
            Habit::Never => {}
        }
        Ok(())
    }

    /// Принимает оплаты, запланированные на [day].
    async fn collect(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.world.payments)
            .into_iter()
            .partition(|it| it.day == day);
        self.world.payments = rest;
        for it in due {
            let cash_account = *self.random.pick(&self.world.cash_accounts)?;
            let payment = Payment {
                cash: vec![(cash_account, it.amount)],
                from_advance: None,
            };
            let ledger = Ledger::new(self.now());
            client_payments::pay(
                self.ctx,
                tx,
                &ledger,
                Some(it.sale_id),
                it.client_id,
                &payment,
                day,
                None,
            )
            .await?;
        }
        Ok(())
    }

    /// Занятия дня [day]: редкая отмена, отметки по вероятности посещения, изредка разовый участник, закрытие
    /// журнала. В последние три дня до сегодня часть журналов остаётся открытой; сегодняшние не трогаются.
    async fn hold(
        &mut self,
        tx: &mut Transaction<'_, Postgres>,
        day: Date,
    ) -> Result<(), AppError> {
        if day >= self.today {
            return Ok(());
        }
        let recent = day >= plus(self.today, -3);
        let rows: Vec<(SessionId, GroupId, jiff_sqlx::Time)> = sqlx::query_as(
            "SELECT id, group_id, start_time FROM sessions
             WHERE org_id = $1 AND date = $2 AND status = 'scheduled'
             ORDER BY date, start_time",
        )
        .bind(self.ctx.org_id)
        .bind(day.to_sqlx())
        .fetch_all(&mut **tx)
        .await?;
        let mut scheduled = Vec::new();
        for (id, group_id, start) in rows {
            let group = self.world.group(group_id)?;
            scheduled.push((
                start.to_jiff(),
                group.name.clone(),
                id,
                group_id,
                group.branch_id,
            ));
        }
        scheduled.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        for (_, _, id, group_id, branch_id) in scheduled {
            let ctx = self.in_branch(branch_id);
            if self.random.next_double() < 0.02 {
                sessions::by_id(&ctx, tx, id)
                    .await?
                    .cancel(&ctx, tx, self.now())
                    .await?;
                continue;
            }
            let leave_open =
                recent && (!self.open_journal_left || self.random.next_double() < 0.25);
            self.open_journal_left = self.open_journal_left || leave_open;
            self.hold_session(tx, &ctx, id, group_id, day, leave_open)
                .await?;
        }
        Ok(())
    }

    /// Проводит занятие [session_id] группы [group_id] дня [day]; при [leave_open] отмечает часть участников
    /// и не закрывает журнал.
    async fn hold_session(
        &mut self,
        tx: &mut Transaction<'_, Postgres>,
        ctx: &EmployeeCtx,
        session_id: SessionId,
        group_id: GroupId,
        day: Date,
        leave_open: bool,
    ) -> Result<(), AppError> {
        let branch_id = self.world.group(group_id)?.branch_id;
        let regular: Vec<ClientId> = attendance::by_id(ctx, tx, session_id)
            .await?
            .participants()
            .iter()
            .map(|it| it.client_id)
            .collect();
        let mut guest = None;
        if !leave_open && self.random.next_double() < 0.06 {
            let candidates: Vec<ClientId> = self
                .world
                .clients
                .iter()
                .filter(|it| {
                    it.branch_id == branch_id
                        && !it.groups.is_empty()
                        && !it.churned_by(day)
                        && !regular.contains(&it.id)
                })
                .map(|it| it.id)
                .collect();
            if let Some(id) = self.random.pick_or_none(&candidates).copied() {
                attendance::by_id(ctx, tx, session_id)
                    .await?
                    .add_one_time(ctx, tx, id)
                    .await?;
                guest = Some(id);
            }
        }
        let journal = attendance::by_id(ctx, tx, session_id).await?;
        let mut participants = Vec::new();
        for participant in journal.participants() {
            let position = self.world.client(participant.client_id)?;
            participants.push((
                self.world.clients[position].index,
                position,
                participant.kind,
            ));
        }
        participants.sort_by_key(|it| it.0);
        for (_, position, kind) in participants {
            if leave_open && self.random.next_double() < 0.5 {
                continue;
            }
            let client = &self.world.clients[position];
            let client_id = client.id;
            let usable = client
                .membership
                .as_ref()
                .is_some_and(|it| it.usable(group_id, day));
            let frozen = client
                .membership
                .as_ref()
                .is_some_and(|it| it.frozen_on(day));
            let present = if kind == ParticipationKind::OneTime {
                guest == Some(client_id)
            } else {
                let attendance = client.attendance;
                !client.churned_by(day) && usable && self.random.next_double() < attendance
            };
            let mark = if present {
                let labels =
                    if !self.world.present_labels.is_empty() && self.random.next_double() < 0.05 {
                        vec![*self.random.pick(&self.world.present_labels)?]
                    } else {
                        Vec::new()
                    };
                if !leave_open
                    && usable
                    && let Some(membership) = self.world.clients[position].membership.as_mut()
                {
                    membership.remaining = membership.remaining.map(|it| it - 1);
                }
                AttendanceMark::from(Some(AttendancePresence::Present), &labels)?
            } else {
                let label = match self.world.freeze_label {
                    Some(label) if frozen => label,
                    _ => *self.random.pick(&self.world.absent_labels)?,
                };
                AttendanceMark::from(Some(AttendancePresence::Absent), &[label])?
            };
            journal.mark(ctx, tx, client_id, &mark, self.now()).await?;
        }
        if !leave_open {
            sessions::by_id(ctx, tx, session_id)
                .await?
                .complete(ctx, tx, self.now())
                .await?;
        }
        Ok(())
    }

    /// Задачи дня [day]: новые с исполнителями и закрытие запланированных; последняя неделя остаётся открытой.
    async fn work(&mut self, tx: &mut PgConnection, day: Date) -> Result<(), AppError> {
        let closing: Vec<TaskId> = self
            .world
            .tasks
            .iter()
            .filter(|it| it.1 == Some(day))
            .map(|it| it.0)
            .collect();
        for id in closing {
            let now = self.now();
            tasks::by_id(self.ctx, tx, id)
                .await?
                .complete(self.ctx, now)?
                .save(tx, now)
                .await?;
        }
        let candidates: Vec<ClientId> = self
            .world
            .clients
            .iter()
            .filter(|it| !it.groups.is_empty())
            .map(|it| it.id)
            .collect();
        if candidates.is_empty()
            || self.world.task_assignees.is_empty()
            || (day != self.today && self.random.next_double() >= 0.3)
        {
            return Ok(());
        }
        let id = TaskId::generate();
        let (title, description) = *self.random.pick(&TASKS)?;
        let due: jiff_sqlx::Timestamp = sqlx::query_scalar(
            "SELECT ($2::date + time '12:00') AT TIME ZONE timezone FROM organizations WHERE id = $1",
        )
        .bind(self.ctx.org_id)
        .bind(plus(day, 2).to_sqlx())
        .fetch_one(&mut *tx)
        .await?;
        let client_id = *self.random.pick(&candidates)?;
        let fields = TaskFields {
            title: name_of(title)?,
            description: description.to_owned(),
            client_id: Some(client_id),
            due_date: Some(due.to_jiff()),
            due_date_end: None,
        };
        let now = self.now();
        let assignee = *self.random.pick(&self.world.task_assignees)?;
        tasks::create(Actor::Employee(self.ctx), tx, id, fields, now)
            .await?
            .assign_to(self.ctx, assignee)?
            .save(tx, now)
            .await?;
        let closes = day <= plus(self.today, -7) && self.random.next_double() < 0.85;
        let close_on = if closes {
            Some(plus(day, 1 + self.random.next_below(6)?))
        } else {
            None
        };
        self.world.tasks.push((id, close_on));
        Ok(())
    }
}

/// Создаёт роль [name] с правами [permissions] организации [ctx].
async fn role(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    name: &str,
    permissions: &[UserPermission],
) -> Result<Uuid, AppError> {
    let role = Role::new(Uuid::now_v7(), name_of(name)?, permissions);
    role.create(ctx, tx).await?;
    Ok(role.id)
}

/// Определения кастомных полей клиента наполнения.
fn client_fields() -> Result<Vec<CustomFieldDefinition>, AppError> {
    let common = |field_key: &str, label: &str| -> Result<CustomFieldCommon, AppError> {
        Ok(CustomFieldCommon {
            field_key: key(field_key)?,
            label: label.to_owned(),
            is_required: false,
            is_searchable: false,
            is_sortable: false,
        })
    };
    Ok(vec![
        CustomFieldDefinition::Select {
            common: common(LEVEL_FIELD, "Уровень подготовки")?,
            options: LEVELS.iter().map(|it| (*it).to_owned()).collect(),
        },
        CustomFieldDefinition::Bool {
            common: common(MEDICAL_FIELD, "Есть медицинская справка")?,
        },
        CustomFieldDefinition::Text {
            common: common(PARENT_FIELD, "Имя родителя")?,
            min_length: None,
            max_length: None,
        },
    ])
}

/// Контакт [kind] со значением [value] без комментария.
fn contact(kind: ContactType, value: String) -> ClientContact {
    ClientContact {
        id: ClientContactId::generate(),
        kind,
        value,
        label: None,
        is_primary: false,
    }
}

/// Непустое название из константы наполнения.
fn name_of(value: &str) -> Result<NonBlankName, AppError> {
    NonBlankName::try_from(value.to_owned())
}

/// Ключ кастомного поля из константы наполнения.
fn key(value: &str) -> Result<CustomFieldKey, AppError> {
    CustomFieldKey::try_from(value.to_owned())
}

/// День [date] плюс [days] дней.
fn plus(date: Date, days: i32) -> Date {
    date.saturating_add(days.days())
}

/// Дней от [from] до [to] — `daysUntil`.
fn days_until(from: Date, to: Date) -> i32 {
    (to - from).get_days()
}

/// Неотрицательное число как индекс.
fn usize_of(value: i32) -> usize {
    usize::try_from(value).unwrap_or_default()
}

/// Длина коллекции как `Int` Kotlin.
fn count_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Длина коллекции как счётчик итога.
fn count(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// Ошибка сервера с текстом [message].
fn internal(message: String) -> AppError {
    AppError::Internal(anyhow::anyhow!(message))
}

/// Первые клиенты с заранее заданными ролями в истории.
const FORCED_CLIENTS: i32 = 7;
/// Клиент, который состоит во всех группах своего филиала.
const ALL_GROUPS_CLIENT: i32 = 0;
/// Клиент без групп.
const LEAD_CLIENT: i32 = 1;
/// Клиент с авансом.
const ADVANCE_CLIENT: i32 = 2;
/// Клиент, который не платит.
const NEVER_CLIENT: i32 = 3;
/// Клиент, который платит частями.
const PARTS_CLIENT: i32 = 4;
/// Клиент, который платит с задержкой.
const LATE_CLIENT: i32 = 5;
/// Клиент, который уходит.
const CHURN_CLIENT: i32 = 6;

/// Источник клиентов, который создаёт наполнение.
const PARTNER_LEAD_SOURCE: &str = "Партнёрская акция";
/// Метка отсутствия на время заморозки.
const FREEZE_LABEL: &str = "Заморозка";
/// Метка отсутствия, если у организации нет ни одной действующей.
const ABSENT_LABEL: &str = "Не пришёл без причины";
/// Тип сущности кастомных полей клиента.
const CLIENT_FIELDS: &str = "CLIENT";
/// Ключ поля уровня подготовки.
const LEVEL_FIELD: &str = "level";
/// Ключ поля медицинской справки.
const MEDICAL_FIELD: &str = "medical_certificate";
/// Ключ поля имени родителя.
const PARENT_FIELD: &str = "parent_name";
/// Варианты уровня подготовки.
const LEVELS: [&str; 3] = ["Новичок", "Средний", "Продвинутый"];
/// Названия дополнительных филиалов.
const BRANCH_NAMES: [&str; 3] = ["Филиал на Лесной", "Филиал на Садовой", "Филиал в Заречье"];
/// Названия дополнительных залов каждого филиала.
const HALL_NAMES: [&str; 2] = ["Большой зал", "Малый зал"];
/// Дисциплины организации.
const DISCIPLINES: [&str; 14] = [
    "Бокс",
    "Йога",
    "Танцы",
    "Карате",
    "Гимнастика",
    "Плавание",
    "Футбол",
    "Шахматы",
    "Акробатика",
    "Теннис",
    "Самбо",
    "Скалолазание",
    "Растяжка",
    "Капоэйра",
];
/// Уровни групп внутри дисциплины.
const GROUP_LEVELS: [&str; 5] = [
    "начинающие",
    "продолжающие",
    "дети 6–9 лет",
    "подростки",
    "взрослые",
];
/// Дни недели по порядку `DayOfWeek.ordinal`.
const DAYS: [DayOfWeek; 7] = [
    DayOfWeek::Monday,
    DayOfWeek::Tuesday,
    DayOfWeek::Wednesday,
    DayOfWeek::Thursday,
    DayOfWeek::Friday,
    DayOfWeek::Saturday,
    DayOfWeek::Sunday,
];
/// Наборы дней недели расписания.
const SLOT_PATTERNS: [&[DayOfWeek]; 5] = [
    &[DayOfWeek::Monday, DayOfWeek::Wednesday, DayOfWeek::Friday],
    &[DayOfWeek::Tuesday, DayOfWeek::Thursday],
    &[DayOfWeek::Tuesday, DayOfWeek::Thursday, DayOfWeek::Saturday],
    &[DayOfWeek::Monday, DayOfWeek::Wednesday],
    &[DayOfWeek::Saturday, DayOfWeek::Sunday],
];
/// Часы начала занятий.
const START_HOURS: [i8; 8] = [9, 10, 11, 16, 17, 18, 19, 20];
/// Причины заморозки.
const FREEZE_REASONS: [&str; 4] = ["Болезнь", "Отпуск", "Командировка", "Сессия в институте"];
/// Заголовки и описания задач администраторов.
const TASKS: [(&str, &str); 5] = [
    (
        "Позвонить по продлению",
        "Абонемент заканчивается, предложить продление",
    ),
    ("Напомнить об оплате", "Есть неоплаченная продажа"),
    (
        "Уточнить расписание",
        "Клиент просил подобрать удобное время",
    ),
    (
        "Пригласить на открытую тренировку",
        "Рассказать о мероприятии в субботу",
    ),
    ("Собрать документы", "Нужна медицинская справка"),
];
