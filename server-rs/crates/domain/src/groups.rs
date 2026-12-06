//! Группы и их расписание — аналог `domain/groups` (`Groups`, `DbGroup`, `AuditGroups`, `GroupSchedule`,
//! `DbGroupSchedule`) и `usecases/groups/SetGroupSchedule.kt`.
//!
//! Расписание группой не владеет: у слота есть период действия, поэтому «расписание группы» без даты не
//! существует; меняется оно [`set_schedule_from`], читается проекциями `read::groups`.

use std::collections::HashSet;

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::DayOfWeek;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{BranchId, DisciplineId, EmployeeId, GroupId, HallId, SlotId};
use athletica_core::time::{LocalDate, LocalTime};
use athletica_core::values::NonBlankName;
use i18n::clients::GROUP_NOT_FOUND;
use i18n::groups::{
    GROUP_ALREADY_EXISTS, GROUP_NAME_ALREADY_EXISTS, SCHEDULE_EFFECTIVE_FROM_IN_PAST,
    duplicate_schedule_slot, schedule_end_before_start,
};
use i18n::org::EMPLOYEE_NOT_FOUND;
use i18n::refdata::{DISCIPLINE_NOT_FOUND, HALL_NOT_FOUND};
use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit::{self, AuditAction};
use crate::notifications::{self, GroupScheduleChanged};
use crate::{employees, schedule_sync};

/// Группа — постоянный состав занимающихся в одном филиале.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Идентификатор группы.
    id: GroupId,
    /// Филиал группы.
    branch_id: BranchId,
    /// Название группы.
    name: String,
    /// Дисциплины группы.
    disciplines: Vec<DisciplineId>,
    /// Тренеры группы — шаблон состава тренеров занятий.
    employee_ids: Vec<EmployeeId>,
    /// Показываются ли занятия группы в виджетах расписания.
    shown_in_widgets: bool,
    /// Тренеры заменены: [`Group::save`] проверит их доступ к филиалу и сверит занятия.
    employees_changed: bool,
}

impl Group {
    /// Создаёт группу [id] в текущем филиале сотрудника [ctx] — `DbGroups.new` с аудитом `AuditGroups.new`.
    /// Название, занятое в организации, — `GROUP_NAME_ALREADY_EXISTS`, занятый идентификатор —
    /// `GROUP_ALREADY_EXISTS`; дисциплина не из организации — `DISCIPLINE_NOT_FOUND`, тренер не из организации
    /// или без доступа к филиалу — `EMPLOYEE_NOT_FOUND`. Расписание задаётся отдельно ([`set_schedule_from`]).
    pub async fn create(
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        id: GroupId,
        name: NonBlankName,
        disciplines: Vec<DisciplineId>,
        employee_ids: &[EmployeeId],
        shown_in_widgets: bool,
    ) -> Result<Self, AppError> {
        let name: String = name.into();
        sqlx::query(
            "INSERT INTO groups (id, org_id, branch_id, name, shown_in_widgets) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(&name)
        .bind(shown_in_widgets)
        .execute(&mut *tx)
        .await
        .on_violation("uq_groups_org_name", || {
            AppError::domain(
                "GROUP_NAME_ALREADY_EXISTS",
                GROUP_NAME_ALREADY_EXISTS.get(ctx.lang),
            )
        })
        .on_violation("groups_pkey", || {
            AppError::domain("GROUP_ALREADY_EXISTS", GROUP_ALREADY_EXISTS.get(ctx.lang))
        })?;
        insert_disciplines(ctx, tx, id, &disciplines).await?;
        let employee_ids = coaches(ctx, tx, employee_ids, ctx.branch_id).await?;
        insert_employees(tx, id, &employee_ids).await?;
        let data = json!({
            "id": id,
            "name": name,
            "disciplineIds": disciplines,
            "employeeIds": employee_ids,
            "shownInWidgets": shown_in_widgets,
        });
        audit::log(ctx, tx, AuditAction::Create, "group", id, Some(data)).await?;
        Ok(Self {
            id,
            branch_id: ctx.branch_id,
            name,
            disciplines,
            employee_ids,
            shown_in_widgets,
            employees_changed: false,
        })
    }

    /// Идентификатор группы.
    pub fn id(&self) -> GroupId {
        self.id
    }

    /// Филиал группы.
    pub fn branch_id(&self) -> BranchId {
        self.branch_id
    }

    /// Название группы.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Копия с названием [name], без записи в БД.
    pub fn with_new_name(self, name: NonBlankName) -> Self {
        Self {
            name: name.into(),
            ..self
        }
    }

    /// Копия с дисциплинами [disciplines], без записи в БД.
    pub fn with_new_disciplines(self, disciplines: Vec<DisciplineId>) -> Self {
        Self {
            disciplines,
            ..self
        }
    }

    /// Копия с тренерами [employee_ids], без записи в БД: доступ тренеров к филиалу группы проверит и занятия
    /// сверит [`Group::save`].
    pub fn with_new_employees(self, employee_ids: Vec<EmployeeId>) -> Self {
        Self {
            employee_ids,
            employees_changed: true,
            ..self
        }
    }

    /// Копия с признаком показа в виджетах [shown], без записи в БД.
    pub fn with_shown_in_widgets(self, shown: bool) -> Self {
        Self {
            shown_in_widgets: shown,
            ..self
        }
    }

    /// Сохраняет группу в организации [ctx] — `DbGroup.save` с аудитом `AuditGroup.save`: название и признак
    /// виджетов, дисциплины и тренеры целиком. Заменённые тренеры проверяются на доступ к филиалу
    /// (`EMPLOYEE_NOT_FOUND`), после записи будущие занятия сверяются на дату [today] организации.
    pub async fn save(
        self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        today: Date,
    ) -> Result<(), AppError> {
        let employee_ids = if self.employees_changed {
            coaches(ctx, tx, &self.employee_ids, self.branch_id).await?
        } else {
            self.employee_ids
        };
        let updated = sqlx::query(
            "UPDATE groups SET name = $3, shown_in_widgets = $4 WHERE id = $1 AND org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(&self.name)
        .bind(self.shown_in_widgets)
        .execute(&mut *tx)
        .await
        .on_violation("uq_groups_org_name", || {
            AppError::domain(
                "GROUP_NAME_ALREADY_EXISTS",
                GROUP_NAME_ALREADY_EXISTS.get(ctx.lang),
            )
        })?;
        athletica_core::ensure!(
            updated.rows_affected() > 0,
            "GROUP_NOT_FOUND",
            GROUP_NOT_FOUND.get(ctx.lang)
        );
        sqlx::query("DELETE FROM group_disciplines WHERE group_id = $1")
            .bind(self.id)
            .execute(&mut *tx)
            .await?;
        insert_disciplines(ctx, tx, self.id, &self.disciplines).await?;
        sqlx::query("DELETE FROM group_employees WHERE group_id = $1")
            .bind(self.id)
            .execute(&mut *tx)
            .await?;
        insert_employees(tx, self.id, &employee_ids).await?;
        if self.employees_changed {
            schedule_sync::sync(ctx, tx, today).await?;
        }
        let data = json!({
            "name": self.name,
            "disciplines": self.disciplines,
            "employeeIds": employee_ids,
            "shownInWidgets": self.shown_in_widgets,
        });
        audit::log(ctx, tx, AuditAction::Update, "group", self.id, Some(data)).await
    }
}

/// Группа [id] текущего филиала организации [ctx]; `GROUP_NOT_FOUND`, если её нет. В Kotlin `DbGroups.byId`
/// видит группы всех филиалов организации (server-rs/README.md, раздел 4).
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: GroupId,
) -> Result<Group, AppError> {
    let row: Option<(BranchId, String, bool)> = sqlx::query_as(
        "SELECT branch_id, name, shown_in_widgets FROM groups WHERE id = $1 AND org_id = $2 AND branch_id = $3",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (branch_id, name, shown_in_widgets) =
        athletica_core::ensure_some!(row, "GROUP_NOT_FOUND", GROUP_NOT_FOUND.get(ctx.lang));
    let disciplines =
        sqlx::query_scalar("SELECT discipline_id FROM group_disciplines WHERE group_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    let employee_ids =
        sqlx::query_scalar("SELECT employee_id FROM group_employees WHERE group_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    Ok(Group {
        id,
        branch_id,
        name,
        disciplines,
        employee_ids,
        shown_in_widgets,
        employees_changed: false,
    })
}

/// Привязывает к группе [group_id] дисциплины [disciplines] организации [ctx], повторы — один раз;
/// дисциплина другой организации или несуществующая — `DISCIPLINE_NOT_FOUND` (`insertDisciplines`).
async fn insert_disciplines(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
    disciplines: &[DisciplineId],
) -> Result<(), AppError> {
    let mut seen = HashSet::new();
    for discipline_id in disciplines.iter().filter(|it| seen.insert(**it)) {
        let inserted = sqlx::query(
            "INSERT INTO group_disciplines (group_id, discipline_id)
             SELECT $1, d.id FROM disciplines d WHERE d.id = $2 AND d.org_id = $3",
        )
        .bind(group_id)
        .bind(discipline_id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
        athletica_core::ensure!(
            inserted.rows_affected() > 0,
            "DISCIPLINE_NOT_FOUND",
            DISCIPLINE_NOT_FOUND.get(ctx.lang)
        );
    }
    Ok(())
}

/// Тренеры [employee_ids] без повторов в порядке запроса: каждый — сотрудник организации [ctx] с доступом
/// к филиалу [branch_id], иначе `EMPLOYEE_NOT_FOUND` (`Employee.hasAccessTo`).
async fn coaches(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    employee_ids: &[EmployeeId],
    branch_id: BranchId,
) -> Result<Vec<EmployeeId>, AppError> {
    let mut seen = HashSet::new();
    let ids: Vec<EmployeeId> = employee_ids
        .iter()
        .copied()
        .filter(|it| seen.insert(*it))
        .collect();
    if ids.is_empty() {
        return Ok(ids);
    }
    let raw: Vec<Uuid> = ids.iter().map(|it| it.0).collect();
    let found: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM employees e
          WHERE e.id = ANY($1) AND e.org_id = $2
            AND (e.all_branches_access
                 OR EXISTS (SELECT 1 FROM employee_branches eb
                             WHERE eb.employee_id = e.id AND eb.branch_id = $3))",
    )
    .bind(&raw)
    .bind(ctx.org_id)
    .bind(branch_id)
    .fetch_one(tx)
    .await?;
    athletica_core::ensure!(
        usize::try_from(found).is_ok_and(|it| it == ids.len()),
        "EMPLOYEE_NOT_FOUND",
        EMPLOYEE_NOT_FOUND.get(ctx.lang)
    );
    Ok(ids)
}

/// Записывает тренеров [employee_ids] группы [group_id]; проверены [`coaches`].
async fn insert_employees(
    tx: &mut PgConnection,
    group_id: GroupId,
    employee_ids: &[EmployeeId],
) -> Result<(), AppError> {
    let raw: Vec<Uuid> = employee_ids.iter().map(|it| it.0).collect();
    sqlx::query(
        "INSERT INTO group_employees (group_id, employee_id) SELECT $1, e FROM unnest($2::uuid[]) AS e",
    )
    .bind(group_id)
    .bind(&raw)
    .execute(tx)
    .await?;
    Ok(())
}

/// Правило расписания без периода и идентификатора — то, что задаёт человек (`NewSlot`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewSlot {
    /// День недели.
    pub day_of_week: DayOfWeek,
    /// Время начала занятия.
    pub start_at: Time,
    /// Время окончания занятия.
    pub end_at: Time,
    /// Зал проведения занятия.
    pub hall_id: HallId,
}

impl NewSlot {
    /// Ключ правила внутри расписания группы: день недели и время начала.
    fn key(&self) -> (DayOfWeek, Time) {
        (self.day_of_week, self.start_at)
    }
}

/// Версия слота, действующая на дату, — то, что нужно установке расписания из `ScheduleSlot`.
#[derive(sqlx::FromRow)]
struct StoredSlot {
    /// Идентификатор версии.
    id: SlotId,
    /// День недели — имя значения enum `day_of_week`.
    day_of_week: String,
    /// Время начала.
    start_time: jiff_sqlx::Time,
    /// Время окончания.
    end_time: jiff_sqlx::Time,
    /// Зал.
    hall_id: HallId,
    /// Начало действия, включительно.
    valid_from: jiff_sqlx::Date,
    /// Окончание действия, исключительно; `None` — бессрочно.
    valid_to: Option<jiff_sqlx::Date>,
}

impl StoredSlot {
    /// Совпадает ли версия с правилом [slot] по всем атрибутам, кроме периода (`ScheduleSlot.matches`).
    fn matches(&self, slot: &NewSlot) -> bool {
        self.day_of_week == day_name(slot.day_of_week)
            && self.start_time.to_jiff() == slot.start_at
            && self.end_time.to_jiff() == slot.end_at
            && self.hall_id == slot.hall_id
    }

    /// Ключ версии — день недели и время начала, как [`NewSlot::key`] под тем же днём.
    fn is_key_of(&self, slot: &NewSlot) -> bool {
        self.day_of_week == day_name(slot.day_of_week) && self.start_time.to_jiff() == slot.start_at
    }
}

/// Имя дня недели в БД и в тексте ошибки — как Kotlin `DayOfWeek.name` (`MONDAY`).
fn day_name(day: DayOfWeek) -> String {
    match serde_json::to_value(day) {
        Ok(serde_json::Value::String(name)) => name,
        _ => unreachable!("DayOfWeek пишется строкой"),
    }
}

/// Устанавливает расписание группы [group_id] текущего филиала [ctx] из [slots] с даты [effective_from]
/// (`None` — с [today] организации) и навсегда — `DbGroupSchedule.setFrom`: всё, что действовало с этой даты,
/// включая отложенные изменения, заменяется; расписание до неё сохраняется; занятия сверяются на [today].
/// Дата в прошлом — `SCHEDULE_EFFECTIVE_FROM_IN_PAST`, окончание не позже начала — `INVALID_SCHEDULE_TIME`,
/// повтор дня и времени начала — `DUPLICATE_SCHEDULE_SLOT`, зал не филиала группы — `HALL_NOT_FOUND`.
/// Возвращает дату вступления в силу.
pub async fn set_schedule_from(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
    effective_from: Option<Date>,
    slots: &[NewSlot],
    today: Date,
) -> Result<Date, AppError> {
    let from = effective_from.unwrap_or(today);
    athletica_core::ensure!(
        from >= today,
        "SCHEDULE_EFFECTIVE_FROM_IN_PAST",
        SCHEDULE_EFFECTIVE_FROM_IN_PAST.get(ctx.lang)
    );
    validate(ctx, slots)?;
    require_group(ctx, tx, group_id).await?;
    for slot in slots {
        require_hall(ctx, tx, group_id, slot.hall_id).await?;
    }
    let planned: Vec<SlotId> = sqlx::query_scalar(
        "SELECT id FROM schedule_slots WHERE group_id = $1 AND org_id = $2 AND lower(validity) > $3",
    )
    .bind(group_id)
    .bind(ctx.org_id)
    .bind(from.to_sqlx())
    .fetch_all(&mut *tx)
    .await?;
    for slot_id in planned {
        drop_version(tx, slot_id).await?;
    }
    let current: Vec<StoredSlot> = sqlx::query_as(
        "SELECT ss.id, ss.day_of_week::text AS day_of_week, ss.start_time, ss.end_time, ss.hall_id,
                lower(ss.validity) AS valid_from, upper(ss.validity) AS valid_to
           FROM schedule_slots ss
          WHERE ss.group_id = $1 AND ss.org_id = $2 AND ss.validity @> $3::date
          ORDER BY ss.day_of_week, ss.start_time",
    )
    .bind(group_id)
    .bind(ctx.org_id)
    .bind(from.to_sqlx())
    .fetch_all(&mut *tx)
    .await?;
    let mut kept = HashSet::new();
    for slot in current {
        match slots.iter().find(|it| slot.is_key_of(it)) {
            Some(replacement) if slot.matches(replacement) => {
                kept.insert(replacement.key());
                if slot.valid_to.is_some() {
                    sqlx::query(
                        "UPDATE schedule_slots SET validity = daterange(lower(validity), NULL) WHERE id = $1",
                    )
                    .bind(slot.id)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            _ if slot.valid_from.to_jiff() < from => {
                sqlx::query(
                    "UPDATE schedule_slots SET validity = daterange(lower(validity), $2::date) WHERE id = $1",
                )
                .bind(slot.id)
                .bind(from.to_sqlx())
                .execute(&mut *tx)
                .await?;
            }
            _ => drop_version(tx, slot.id).await?,
        }
    }
    for slot in slots.iter().filter(|it| !kept.contains(&it.key())) {
        sqlx::query(
            "INSERT INTO schedule_slots (id, org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
             VALUES ($1, $2, $3, $4::day_of_week, $5, $6, $7, daterange($8::date, NULL::date))",
        )
        .bind(SlotId::generate())
        .bind(ctx.org_id)
        .bind(group_id)
        .bind(day_name(slot.day_of_week))
        .bind(slot.start_at.to_sqlx())
        .bind(slot.end_at.to_sqlx())
        .bind(slot.hall_id)
        .bind(from.to_sqlx())
        .execute(&mut *tx)
        .await?;
    }
    schedule_sync::sync(ctx, tx, today).await?;
    Ok(from)
}

/// Отклоняет правило с окончанием не позже начала и повтор дня недели с временем начала.
fn validate(ctx: &EmployeeCtx, slots: &[NewSlot]) -> Result<(), AppError> {
    for slot in slots {
        athletica_core::ensure!(
            slot.end_at > slot.start_at,
            "INVALID_SCHEDULE_TIME",
            schedule_end_before_start(
                ctx.lang,
                &LocalTime(slot.start_at).to_string(),
                &LocalTime(slot.end_at).to_string(),
            )
        );
    }
    let duplicate = slots.iter().find(|slot| {
        slots
            .iter()
            .filter(|other| other.key() == slot.key())
            .count()
            > 1
    });
    if let Some(slot) = duplicate {
        return Err(AppError::domain(
            "DUPLICATE_SCHEDULE_SLOT",
            duplicate_schedule_slot(
                ctx.lang,
                &day_name(slot.day_of_week),
                &LocalTime(slot.start_at).to_string(),
            ),
        ));
    }
    Ok(())
}

/// `GROUP_NOT_FOUND`, если группы [group_id] нет в текущем филиале организации [ctx].
async fn require_group(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
) -> Result<(), AppError> {
    let found: Option<GroupId> = sqlx::query_scalar(
        "SELECT id FROM groups WHERE id = $1 AND org_id = $2 AND branch_id = $3",
    )
    .bind(group_id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(tx)
    .await?;
    athletica_core::ensure!(
        found.is_some(),
        "GROUP_NOT_FOUND",
        GROUP_NOT_FOUND.get(ctx.lang)
    );
    Ok(())
}

/// `HALL_NOT_FOUND`, если зал [hall_id] не принадлежит филиалу группы [group_id] организации [ctx].
async fn require_hall(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
    hall_id: HallId,
) -> Result<(), AppError> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM halls h
           JOIN groups g ON g.branch_id = h.branch_id AND g.org_id = h.org_id
          WHERE h.id = $1 AND g.id = $2 AND g.org_id = $3",
    )
    .bind(hall_id)
    .bind(group_id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    athletica_core::ensure!(
        found.is_some(),
        "HALL_NOT_FOUND",
        HALL_NOT_FOUND.get(ctx.lang)
    );
    Ok(())
}

/// Удаляет версию слота [slot_id], открепив от неё занятия: нетронутые удаляются вместе с правилом,
/// изменённые человеком теряют происхождение и остаются (без открепления `ON DELETE RESTRICT` уронил бы
/// транзакцию).
async fn drop_version(tx: &mut PgConnection, slot_id: SlotId) -> Result<(), AppError> {
    let untouched = schedule_sync::untouched("s");
    sqlx::query(&format!(
        "DELETE FROM sessions s WHERE s.origin_slot_id = $1 AND {untouched}"
    ))
    .bind(slot_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE sessions SET origin_slot_id = NULL, origin_date = NULL WHERE origin_slot_id = $1",
    )
    .bind(slot_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM schedule_slots WHERE id = $1")
        .bind(slot_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Устанавливает расписание группы ([`set_schedule_from`]) и уведомляет остальных активных сотрудников
/// с доступом к филиалу группы в момент [now] — `setGroupSchedule`.
pub async fn set_schedule(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
    effective_from: Option<Date>,
    slots: &[NewSlot],
    today: Date,
    now: Timestamp,
) -> Result<(), AppError> {
    let from = set_schedule_from(ctx, tx, group_id, effective_from, slots, today).await?;
    let group = by_id(ctx, tx, group_id).await?;
    let recipients: Vec<EmployeeId> =
        employees::active_ids_with_access_to(ctx, tx, group.branch_id)
            .await?
            .into_iter()
            .filter(|it| *it != ctx.employee.id)
            .collect();
    let content = GroupScheduleChanged {
        group_id,
        group_name: group.name,
        effective_from: LocalDate(from),
        changed_by_name: ctx.employee.name.clone(),
    };
    notifications::send(ctx, tx, &content, &recipients, now).await
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::EmployeeCtx;
    use athletica_core::ids::{DisciplineId, EmployeeId, HallId, OrgId, UserId};
    use athletica_core::testing::{TestDb, employee_ctx};
    use jiff::civil::{date, time};

    use super::*;

    /// Организация с филиалом контекста, залом в нём и автором запроса в `employees`.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        hall: HallId,
    }

    /// Понедельник «сегодня» организации в тестах.
    const TODAY: Date = date(2026, 12, 7);

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    fn slot(day: DayOfWeek, start: i8, end: i8, hall_id: HallId) -> NewSlot {
        NewSlot {
            day_of_week: day,
            start_at: time(start, 0, 0, 0),
            end_at: time(end, 0, 0, 0),
            hall_id,
        }
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
                .bind(ctx.branch_id)
                .bind(ctx.org_id)
                .execute(&db.pool)
                .await
                .unwrap();
            db.insert_employee(&ctx).await.unwrap();
            let hall = HallId::generate();
            sqlx::query(
                "INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Большой')",
            )
            .bind(hall)
            .bind(ctx.org_id)
            .bind(ctx.branch_id)
            .execute(&db.pool)
            .await
            .unwrap();
            Self { db, ctx, hall }
        }

        async fn discipline(&self, org_id: OrgId) -> DisciplineId {
            let id = DisciplineId::generate();
            sqlx::query("INSERT INTO disciplines (id, org_id, name) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(org_id)
                .bind(format!("Дисциплина {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Сотрудник организации [org_id] с логином; [branch] — доступ только к нему, `None` — ко всем.
        async fn employee(&self, org_id: OrgId, branch: Option<BranchId>) -> EmployeeId {
            let id = EmployeeId::generate();
            let user = UserId::generate();
            sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
                .bind(user)
                .bind(user.to_string())
                .execute(&self.db.pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO employees (id, org_id, user_id, name, all_branches_access) VALUES ($1, $2, $3, 'Тренер', $4)",
            )
            .bind(id)
            .bind(org_id)
            .bind(user)
            .bind(branch.is_none())
            .execute(&self.db.pool)
            .await
            .unwrap();
            if let Some(branch) = branch {
                sqlx::query(
                    "INSERT INTO employee_branches (employee_id, branch_id) VALUES ($1, $2)",
                )
                .bind(id)
                .bind(branch)
                .execute(&self.db.pool)
                .await
                .unwrap();
            }
            id
        }

        async fn other_branch(&self) -> BranchId {
            let id = BranchId::generate();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Север')")
                .bind(id)
                .bind(self.ctx.org_id)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn other_org(&self) -> OrgId {
            let id = OrgId::generate();
            sqlx::query("INSERT INTO organizations (id, name) VALUES ($1, 'Другая')")
                .bind(id)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn group(&self, title: &str) -> GroupId {
            let id = GroupId::generate();
            let mut tx = self.db.pool.begin().await.unwrap();
            Group::create(&self.ctx, &mut tx, id, name(title), vec![], &[], true)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            id
        }

        async fn set(
            &self,
            group: GroupId,
            from: Option<Date>,
            today: Date,
            slots: &[NewSlot],
        ) -> Result<Date, AppError> {
            let mut tx = self.db.pool.begin().await.unwrap();
            let from = set_schedule_from(&self.ctx, &mut tx, group, from, slots, today).await?;
            tx.commit().await.unwrap();
            Ok(from)
        }

        /// Версии слотов группы: день, начало, окончание, период — текстом.
        async fn versions(&self, group: GroupId) -> Vec<(String, String, String, String)> {
            sqlx::query_as(
                "SELECT day_of_week::text, start_time::text, end_time::text, validity::text
                   FROM schedule_slots ss WHERE group_id = $1
                  ORDER BY lower(ss.validity), ss.day_of_week, ss.start_time",
            )
            .bind(group)
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
        }

        /// Занятия группы: дата, начало, статус — текстом.
        async fn sessions(&self, group: GroupId) -> Vec<(String, String, String)> {
            sqlx::query_as(
                "SELECT date::text, start_time::text, status::text FROM sessions WHERE group_id = $1 ORDER BY date, start_time",
            )
            .bind(group)
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
        }

        async fn audit(&self, action: &str) -> Vec<serde_json::Value> {
            sqlx::query_scalar(
                "SELECT data FROM audit_logs WHERE entity_type = 'group' AND action_type = $1 ORDER BY id",
            )
            .bind(action)
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
        }
    }

    fn version(
        day: &str,
        start: &str,
        end: &str,
        validity: &str,
    ) -> (String, String, String, String) {
        (day.into(), start.into(), end.into(), validity.into())
    }

    #[tokio::test]
    async fn create_writes_links_and_audit_snapshot() {
        let f = Fixture::new().await;
        let discipline = f.discipline(f.ctx.org_id).await;
        let coach = f.employee(f.ctx.org_id, Some(f.ctx.branch_id)).await;
        let id = GroupId::generate();
        let mut tx = f.db.pool.begin().await.unwrap();
        let group = Group::create(
            &f.ctx,
            &mut tx,
            id,
            name("Мини"),
            vec![discipline, discipline],
            &[coach, coach],
            false,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(group.branch_id(), f.ctx.branch_id);
        let mut conn = f.db.pool.acquire().await.unwrap();
        let loaded = by_id(&f.ctx, &mut conn, id).await.unwrap();
        assert_eq!(loaded.name(), "Мини");
        assert_eq!(loaded.disciplines, vec![discipline]);
        assert_eq!(loaded.employee_ids, vec![coach]);
        assert!(!loaded.shown_in_widgets);
        assert_eq!(
            f.audit("create").await,
            vec![json!({
                "id": id,
                "name": "Мини",
                "disciplineIds": [discipline, discipline],
                "employeeIds": [coach],
                "shownInWidgets": false,
            })]
        );
    }

    #[tokio::test]
    async fn create_rejects_taken_name_and_id() {
        let f = Fixture::new().await;
        let id = f.group("Мини").await;
        let mut tx = f.db.pool.begin().await.unwrap();
        let error = Group::create(
            &f.ctx,
            &mut tx,
            GroupId::generate(),
            name("Мини"),
            vec![],
            &[],
            true,
        )
        .await
        .unwrap_err();
        tx.rollback().await.unwrap();
        assert_eq!(
            error.to_string(),
            "GROUP_NAME_ALREADY_EXISTS: Группа с таким названием уже существует"
        );
        let mut tx = f.db.pool.begin().await.unwrap();
        let error = Group::create(&f.ctx, &mut tx, id, name("Другая"), vec![], &[], true)
            .await
            .unwrap_err();
        tx.rollback().await.unwrap();
        assert_eq!(error.code(), "GROUP_ALREADY_EXISTS");
    }

    #[tokio::test]
    async fn foreign_discipline_and_employee_are_not_found() {
        let f = Fixture::new().await;
        let other = f.other_org().await;
        let foreign_discipline = f.discipline(other).await;
        let foreign_coach = f.employee(other, None).await;
        let other_branch = f.other_branch().await;
        let coach_elsewhere = f.employee(f.ctx.org_id, Some(other_branch)).await;

        let mut tx = f.db.pool.begin().await.unwrap();
        let error = Group::create(
            &f.ctx,
            &mut tx,
            GroupId::generate(),
            name("С чужой дисциплиной"),
            vec![foreign_discipline],
            &[],
            true,
        )
        .await
        .unwrap_err();
        tx.rollback().await.unwrap();
        assert_eq!(
            error.to_string(),
            "DISCIPLINE_NOT_FOUND: Дисциплина не найдена"
        );
        for coach in [foreign_coach, coach_elsewhere] {
            let mut tx = f.db.pool.begin().await.unwrap();
            let error = Group::create(
                &f.ctx,
                &mut tx,
                GroupId::generate(),
                name("С тренером"),
                vec![],
                &[coach],
                true,
            )
            .await
            .unwrap_err();
            tx.rollback().await.unwrap();
            assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND", "{coach}");
        }

        let id = f.group("Мини").await;
        let mut tx = f.db.pool.begin().await.unwrap();
        let error = by_id(&f.ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new_disciplines(vec![foreign_discipline])
            .save(&f.ctx, &mut tx, TODAY)
            .await
            .unwrap_err();
        tx.rollback().await.unwrap();
        assert_eq!(error.code(), "DISCIPLINE_NOT_FOUND");
        let mut tx = f.db.pool.begin().await.unwrap();
        let error = by_id(&f.ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new_employees(vec![coach_elsewhere])
            .save(&f.ctx, &mut tx, TODAY)
            .await
            .unwrap_err();
        tx.rollback().await.unwrap();
        assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND");
    }

    #[tokio::test]
    async fn group_of_other_branch_or_org_is_not_found() {
        let f = Fixture::new().await;
        let id = f.group("Мини").await;
        let mut conn = f.db.pool.acquire().await.unwrap();
        let other_branch = EmployeeCtx {
            branch_id: f.other_branch().await,
            ..f.ctx.clone()
        };
        let other_org = employee_ctx(f.other_org().await);
        for ctx in [other_branch, other_org] {
            let error = by_id(&ctx, &mut conn, id).await.unwrap_err();
            assert_eq!(error.to_string(), "GROUP_NOT_FOUND: Группа не найдена");
        }
        let error = set_schedule_from(
            &EmployeeCtx {
                branch_id: BranchId::generate(),
                ..f.ctx.clone()
            },
            &mut conn,
            id,
            None,
            &[],
            TODAY,
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "GROUP_NOT_FOUND");
    }

    #[tokio::test]
    async fn save_replaces_fields_and_writes_update_snapshot() {
        let f = Fixture::new().await;
        let id = f.group("Мини").await;
        let discipline = f.discipline(f.ctx.org_id).await;
        let coach = f.employee(f.ctx.org_id, None).await;
        let mut tx = f.db.pool.begin().await.unwrap();
        by_id(&f.ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new_name(name("Макси"))
            .with_new_disciplines(vec![discipline])
            .with_new_employees(vec![coach])
            .with_shown_in_widgets(false)
            .save(&f.ctx, &mut tx, TODAY)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(
            f.audit("update").await,
            vec![json!({
                "name": "Макси",
                "disciplines": [discipline],
                "employeeIds": [coach],
                "shownInWidgets": false,
            })]
        );
        let other = f.group("Мини").await;
        let mut tx = f.db.pool.begin().await.unwrap();
        let error = by_id(&f.ctx, &mut tx, other)
            .await
            .unwrap()
            .with_new_name(name("Макси"))
            .save(&f.ctx, &mut tx, TODAY)
            .await
            .unwrap_err();
        tx.rollback().await.unwrap();
        assert_eq!(error.code(), "GROUP_NAME_ALREADY_EXISTS");
    }

    #[tokio::test]
    async fn schedule_versions_follow_kotlin_rules() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let monday = slot(DayOfWeek::Monday, 10, 11, f.hall);
        let wednesday = slot(DayOfWeek::Wednesday, 18, 19, f.hall);
        assert_eq!(
            f.set(group, None, TODAY, &[monday, wednesday])
                .await
                .unwrap(),
            TODAY
        );

        let later = date(2026, 12, 14);
        let longer = slot(DayOfWeek::Wednesday, 18, 20, f.hall);
        let friday = slot(DayOfWeek::Friday, 9, 10, f.hall);
        f.set(group, Some(later), TODAY, &[monday, longer, friday])
            .await
            .unwrap();
        assert_eq!(
            f.versions(group).await,
            [
                version("MONDAY", "10:00:00", "11:00:00", "[2026-12-07,)"),
                version(
                    "WEDNESDAY",
                    "18:00:00",
                    "19:00:00",
                    "[2026-12-07,2026-12-14)"
                ),
                version("WEDNESDAY", "18:00:00", "20:00:00", "[2026-12-14,)"),
                version("FRIDAY", "09:00:00", "10:00:00", "[2026-12-14,)"),
            ]
        );

        f.set(group, Some(date(2026, 12, 10)), TODAY, &[monday])
            .await
            .unwrap();
        assert_eq!(
            f.versions(group).await,
            [
                version("MONDAY", "10:00:00", "11:00:00", "[2026-12-07,)"),
                version(
                    "WEDNESDAY",
                    "18:00:00",
                    "19:00:00",
                    "[2026-12-07,2026-12-10)"
                ),
            ],
            "отложенное изменение с более поздней даты отменено, исчезнувший слот закрыт"
        );

        f.set(group, Some(date(2026, 12, 10)), TODAY, &[monday])
            .await
            .unwrap();
        assert_eq!(
            f.versions(group).await.len(),
            2,
            "повторная установка сохраняет версии"
        );

        f.set(group, None, TODAY, &[]).await.unwrap();
        assert!(
            f.versions(group).await.is_empty(),
            "версии, начавшиеся в день установки, удаляются, а не закрываются"
        );
    }

    #[tokio::test]
    async fn schedule_rejects_bad_input() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let monday = slot(DayOfWeek::Monday, 10, 11, f.hall);
        let past = f
            .set(group, Some(date(2026, 12, 6)), TODAY, &[monday])
            .await
            .unwrap_err();
        assert_eq!(
            past.to_string(),
            "SCHEDULE_EFFECTIVE_FROM_IN_PAST: Расписание нельзя изменить задним числом"
        );
        let backwards = f
            .set(
                group,
                None,
                TODAY,
                &[slot(DayOfWeek::Monday, 11, 10, f.hall)],
            )
            .await
            .unwrap_err();
        assert_eq!(
            backwards.to_string(),
            "INVALID_SCHEDULE_TIME: Время окончания должно быть позже времени начала: 11:00 – 10:00"
        );
        let duplicate = f
            .set(
                group,
                None,
                TODAY,
                &[monday, slot(DayOfWeek::Monday, 10, 12, f.hall)],
            )
            .await
            .unwrap_err();
        assert_eq!(
            duplicate.to_string(),
            "DUPLICATE_SCHEDULE_SLOT: Слот повторяется в расписании: MONDAY 10:00"
        );
        let elsewhere = HallId::generate();
        sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Чужой')")
            .bind(elsewhere)
            .bind(f.ctx.org_id)
            .bind(f.other_branch().await)
            .execute(&f.db.pool)
            .await
            .unwrap();
        let hall = f
            .set(
                group,
                None,
                TODAY,
                &[slot(DayOfWeek::Monday, 10, 11, elsewhere)],
            )
            .await
            .unwrap_err();
        assert_eq!(hall.to_string(), "HALL_NOT_FOUND: Зал не найден");
        assert!(f.versions(group).await.is_empty());
    }

    #[tokio::test]
    async fn sync_materializes_sessions_and_keeps_touched_ones() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let coach = f.employee(f.ctx.org_id, None).await;
        let monday = slot(DayOfWeek::Monday, 10, 11, f.hall);
        f.set(group, None, TODAY, &[monday]).await.unwrap();
        let sessions = f.sessions(group).await;
        assert_eq!(
            sessions.len(),
            13,
            "понедельники с 7 декабря по 1 марта: горизонт 7 марта"
        );
        assert_eq!(
            sessions[0],
            ("2026-12-07".into(), "10:00:00".into(), "scheduled".into())
        );
        assert_eq!(sessions[12].0, "2027-03-01");

        sqlx::query(
            "UPDATE sessions SET status = 'cancelled' WHERE group_id = $1 AND date = '2026-12-14'",
        )
        .bind(group)
        .execute(&f.db.pool)
        .await
        .unwrap();
        let mut tx = f.db.pool.begin().await.unwrap();
        by_id(&f.ctx, &mut tx, group)
            .await
            .unwrap()
            .with_new_employees(vec![coach])
            .save(&f.ctx, &mut tx, TODAY)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let coached: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_employees se JOIN sessions s ON s.id = se.session_id WHERE s.group_id = $1",
        )
        .bind(group)
        .fetch_one(&f.db.pool)
        .await
        .unwrap();
        assert_eq!(
            coached, 12,
            "тренер назначен всем нетронутым занятиям, кроме отменённого"
        );

        f.set(
            group,
            Some(date(2026, 12, 8)),
            TODAY,
            &[slot(DayOfWeek::Monday, 12, 13, f.hall)],
        )
        .await
        .unwrap();
        let sessions = f.sessions(group).await;
        assert_eq!(
            sessions[0],
            ("2026-12-07".into(), "10:00:00".into(), "scheduled".into())
        );
        assert_eq!(
            sessions[1],
            ("2026-12-14".into(), "10:00:00".into(), "cancelled".into())
        );
        assert_eq!(
            sessions[2],
            ("2026-12-14".into(), "12:00:00".into(), "scheduled".into())
        );
        assert_eq!(sessions.len(), 14);
    }

    #[tokio::test]
    async fn set_schedule_notifies_other_active_employees_of_branch() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let colleague = f.employee(f.ctx.org_id, Some(f.ctx.branch_id)).await;
        let other_branch = f.other_branch().await;
        f.employee(f.ctx.org_id, Some(other_branch)).await;
        let blocked = f.employee(f.ctx.org_id, None).await;
        sqlx::query(
            "UPDATE employees SET blocked_at = TIMESTAMPTZ '2026-12-01 10:00Z' WHERE id = $1",
        )
        .bind(blocked)
        .execute(&f.db.pool)
        .await
        .unwrap();
        let now = "2026-12-07T09:00:00Z".parse().unwrap();
        let mut tx = f.db.pool.begin().await.unwrap();
        let from = date(2026, 12, 9);
        set_schedule(
            &f.ctx,
            &mut tx,
            group,
            Some(from),
            &[slot(DayOfWeek::Monday, 10, 11, f.hall)],
            TODAY,
            now,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let (content, created_at): (serde_json::Value, jiff_sqlx::Timestamp) =
            sqlx::query_as("SELECT content, created_at FROM notifications WHERE org_id = $1")
                .bind(f.ctx.org_id)
                .fetch_one(&f.db.pool)
                .await
                .unwrap();
        assert_eq!(
            content,
            json!({
                "kind": "group_schedule_changed",
                "groupId": group,
                "groupName": "Мини",
                "effectiveFrom": "2026-12-09",
                "changedByName": "Сотрудник",
            })
        );
        assert_eq!(created_at.to_jiff(), now);
        let recipients: Vec<EmployeeId> =
            sqlx::query_scalar("SELECT employee_id FROM notification_recipients")
                .fetch_all(&f.db.pool)
                .await
                .unwrap();
        assert_eq!(
            recipients,
            vec![colleague],
            "без автора, заблокированного и сотрудника другого филиала"
        );
    }
}
