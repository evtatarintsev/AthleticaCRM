//! Страница «Расписание» — аналог `read/schedule/DbScheduleView` и `ScheduleColor.kt`.
//!
//! Занятия текущего филиала (через группу занятия) за период с названиями группы, зала, тренеров и
//! дисциплин и ключом палитры карточки. Только читает уже материализованные занятия; занятия без группы
//! отсекает сам `JOIN groups`.

use api::generated::models::{
    ScheduleCoachSchema, ScheduleDisciplineSchema, ScheduleGroupSchema, ScheduleHallSchema,
    ScheduleListResponse, ScheduleSessionSchema, SessionColorKey,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::SessionStatus;
use athletica_core::errors::AppError;
use athletica_core::ids::{DisciplineId, EmployeeId, GroupId, HallId, SessionId};
use athletica_core::time::{LocalDate, LocalTime};
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

use crate::session_sql::{COACHES_JSON, COACHES_OVERRIDDEN, IS_MANUAL, RESCHEDULED_FROM};

/// Палитра карточек занятия — `SessionColorKey` без `UNKNOWN`, в порядке спеки (`sessionColorPalette`).
const PALETTE: [SessionColorKey; 8] = [
    SessionColorKey::Orange,
    SessionColorKey::Purple,
    SessionColorKey::Steel,
    SessionColorKey::Cyan,
    SessionColorKey::Green,
    SessionColorKey::Lime,
    SessionColorKey::Lilac,
    SessionColorKey::Grey,
];

/// Запасной ключ палитры карточки занятия (`colorKeyFor`): младшие 64 бита UUID первой дисциплины
/// [first_discipline], а без неё — группы [group_id], по модулю размера палитры, как `Long.mod` Kotlin.
/// Биты UUID, а не хеш, дают один ключ в любом рантайме.
pub fn color_key_for(group_id: GroupId, first_discipline: Option<DisciplineId>) -> SessionColorKey {
    let source = first_discipline.map_or(group_id.0, |it| it.0);
    let least_significant = i64::from_be_bytes(source.as_u64_pair().1.to_be_bytes());
    let size = i64::try_from(PALETTE.len()).unwrap_or(i64::MAX);
    usize::try_from(least_significant.rem_euclid(size))
        .ok()
        .and_then(|index| PALETTE.get(index).copied())
        .unwrap_or(SessionColorKey::Unknown)
}

/// Параметры выборки расписания (`ScheduleQuery`): период включительно, проверенный маршрутом, и фильтры;
/// пустой список — фильтр не задан. Внутри фильтра — «или», между фильтрами — «и».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleQuery {
    /// Первый день периода.
    pub from: Date,
    /// Последний день периода.
    pub to: Date,
    /// Залы занятия.
    pub hall_ids: Vec<HallId>,
    /// Дисциплины группы занятия.
    pub discipline_ids: Vec<DisciplineId>,
    /// Тренеры занятия (состав занятия, а не группы).
    pub employee_ids: Vec<EmployeeId>,
    /// Группы занятия.
    pub group_ids: Vec<GroupId>,
}

/// Строка расписания.
#[derive(sqlx::FromRow)]
struct ScheduleRow {
    /// Занятие.
    id: SessionId,
    /// Группа.
    group_id: GroupId,
    /// Название группы.
    group_name: String,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Статус.
    status: SessionStatus,
    /// Зал.
    hall_id: HallId,
    /// Название зала.
    hall_name: String,
    /// Тренеры занятия по имени.
    coaches: Json<Vec<ScheduleCoachSchema>>,
    /// Дисциплины группы по названию.
    disciplines: Json<Vec<ScheduleDisciplineSchema>>,
    /// Состав тренеров заменён на занятии.
    coaches_overridden: bool,
    /// Дата по расписанию, если занятие перенесено на другой день.
    rescheduled_from: Option<jiff_sqlx::Date>,
    /// Создано вне расписания.
    is_manual: bool,
}

/// Дисциплины группы занятия `s` по названию; первая определяет запасной цвет карточки (`DISCIPLINES_JSON`).
const DISCIPLINES_JSON: &str = "
    (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', d.id, 'name', d.name) ORDER BY d.name, d.id), '[]'::jsonb)
       FROM group_disciplines gd
       JOIN disciplines d ON d.id = gd.discipline_id
      WHERE gd.group_id = s.group_id)";

/// Идентификаторы фильтра [ids] для привязки: пустой — `NULL`, фильтр выключен.
fn filter<T: Copy + Into<Uuid>>(ids: &[T]) -> Option<Vec<Uuid>> {
    (!ids.is_empty()).then(|| ids.iter().map(|it| (*it).into()).collect())
}

/// Занятия текущего филиала организации [ctx] за период и фильтры [query] по дате, времени начала и
/// идентификатору (`DbScheduleView.list`).
pub async fn schedule_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: &ScheduleQuery,
) -> Result<ScheduleListResponse, AppError> {
    let sql = format!(
        "SELECT s.id, s.group_id, g.name AS group_name, s.date, s.start_time, s.end_time, s.status,
                h.id AS hall_id, h.name AS hall_name,
                {COACHES_JSON} AS coaches, {DISCIPLINES_JSON} AS disciplines,
                {COACHES_OVERRIDDEN} AS coaches_overridden,
                {RESCHEDULED_FROM} AS rescheduled_from,
                {IS_MANUAL} AS is_manual
           FROM sessions s
           JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id AND g.branch_id = $2
           JOIN halls h ON h.id = s.hall_id
          WHERE s.org_id = $1 AND s.date BETWEEN $3 AND $4
            AND ($5::uuid[] IS NULL OR s.group_id = ANY($5))
            AND ($6::uuid[] IS NULL OR s.hall_id = ANY($6))
            AND ($7::uuid[] IS NULL OR EXISTS (SELECT 1 FROM session_employees se
                                                WHERE se.session_id = s.id AND se.employee_id = ANY($7)))
            AND ($8::uuid[] IS NULL OR EXISTS (SELECT 1 FROM group_disciplines gd
                                                WHERE gd.group_id = s.group_id AND gd.discipline_id = ANY($8)))
          ORDER BY s.date, s.start_time, s.id"
    );
    let rows: Vec<ScheduleRow> = sqlx::query_as(&sql)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(query.from.to_sqlx())
        .bind(query.to.to_sqlx())
        .bind(filter(&query.group_ids))
        .bind(filter(&query.hall_ids))
        .bind(filter(&query.employee_ids))
        .bind(filter(&query.discipline_ids))
        .fetch_all(conn)
        .await?;
    let sessions = rows
        .into_iter()
        .map(|row| {
            let disciplines = row.disciplines.0;
            ScheduleSessionSchema {
                id: row.id,
                group: ScheduleGroupSchema {
                    id: row.group_id,
                    name: row.group_name,
                },
                date: LocalDate(row.date.to_jiff()),
                start_time: LocalTime(row.start_time.to_jiff()),
                end_time: LocalTime(row.end_time.to_jiff()),
                hall: ScheduleHallSchema {
                    id: row.hall_id,
                    name: row.hall_name,
                },
                coaches: row.coaches.0,
                color_key: color_key_for(row.group_id, disciplines.first().map(|it| it.id)),
                disciplines,
                status: row.status,
                coaches_overridden: row.coaches_overridden,
                rescheduled_from: row.rescheduled_from.map(|it| LocalDate(it.to_jiff())),
                is_manual: row.is_manual,
            }
        })
        .collect();
    Ok(ScheduleListResponse { sessions })
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};

    use super::*;
    use crate::testing::SessionFixture;

    fn query(from: Date, to: Date) -> ScheduleQuery {
        ScheduleQuery {
            from,
            to,
            hall_ids: vec![],
            discipline_ids: vec![],
            employee_ids: vec![],
            group_ids: vec![],
        }
    }

    async fn list(fixture: &SessionFixture, query: &ScheduleQuery) -> Vec<SessionId> {
        let mut conn = fixture.db.pool.acquire().await.unwrap();
        schedule_list(&fixture.ctx, &mut conn, query)
            .await
            .unwrap()
            .sessions
            .into_iter()
            .map(|it| it.id)
            .collect()
    }

    fn uuid(raw: &str) -> Uuid {
        raw.parse().unwrap()
    }

    #[test]
    fn color_key_comes_from_uuid_bits_of_discipline_then_group() {
        let group = GroupId(uuid("00000000-0000-7000-8000-000000000005"));
        let discipline = DisciplineId(uuid("00000000-0000-7000-8000-000000000003"));
        assert_eq!(color_key_for(group, None), SessionColorKey::Lime);
        assert_eq!(
            color_key_for(group, Some(discipline)),
            SessionColorKey::Cyan
        );
        assert_eq!(
            color_key_for(GroupId::generate(), Some(discipline)),
            SessionColorKey::Cyan
        );
        // младшие биты отрицательны как Long: Long.mod даёт неотрицательный остаток
        let negative = GroupId(uuid("00000000-0000-7000-ffff-fffffffffffe"));
        assert_eq!(color_key_for(negative, None), SessionColorKey::Lilac);
        for _ in 0..200 {
            assert_ne!(
                color_key_for(GroupId::generate(), None),
                SessionColorKey::Unknown
            );
        }
    }

    #[tokio::test]
    async fn period_sessions_with_names_coaches_disciplines_and_flags() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let yoga = DisciplineId::generate();
        sqlx::query("INSERT INTO disciplines (id, org_id, name) VALUES ($1, $2, 'Йога')")
            .bind(yoga)
            .bind(fixture.ctx.org_id)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO group_disciplines (group_id, discipline_id) VALUES ($1, $2)")
            .bind(group)
            .bind(yoga)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        let coach = fixture.employee("Тренер").await;
        let session = fixture
            .session(group, date(2026, 12, 7), time(10, 0, 0, 0))
            .await;
        sqlx::query("INSERT INTO session_employees (session_id, employee_id) VALUES ($1, $2)")
            .bind(session)
            .bind(coach)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        sqlx::query(
            "WITH slot AS (
                 INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
                 VALUES ($2, $3, 'SUNDAY', '10:00', '11:00', $4, '[2026-12-01,)') RETURNING id)
             UPDATE sessions SET is_rescheduled = true, origin_slot_id = (SELECT id FROM slot),
                    origin_date = '2026-12-06', is_employee_assignment_overridden = true
              WHERE id = $1",
        )
        .bind(session)
        .bind(fixture.ctx.org_id)
        .bind(group)
        .bind(fixture.hall)
        .execute(&fixture.db.pool)
        .await
        .unwrap();

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let response = schedule_list(
            &fixture.ctx,
            &mut conn,
            &query(date(2026, 12, 1), date(2026, 12, 31)),
        )
        .await
        .unwrap();
        assert_eq!(
            serde_json::to_value(&response).unwrap(),
            serde_json::json!({"sessions": [{
                "id": session, "group": {"id": group, "name": "Утро"}, "date": "2026-12-07",
                "startTime": "10:00", "endTime": "11:00",
                "hall": {"id": fixture.hall, "name": "Большой"},
                "coaches": [{"id": coach, "name": "Тренер"}],
                "disciplines": [{"id": yoga, "name": "Йога"}],
                "status": "SCHEDULED", "colorKey": color_key_for(group, Some(yoga)),
                "coachesOverridden": true, "rescheduledFrom": "2026-12-06", "isManual": false,
            }]})
        );
    }

    #[tokio::test]
    async fn period_bounds_order_and_other_branch() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let north = fixture.branch("Север").await;
        let foreign = fixture.group("Север", north).await;
        let late = fixture
            .session(group, date(2026, 12, 7), time(18, 0, 0, 0))
            .await;
        let early = fixture
            .session(group, date(2026, 12, 7), time(9, 0, 0, 0))
            .await;
        let first = fixture
            .session(group, date(2026, 12, 1), time(20, 0, 0, 0))
            .await;
        fixture
            .session(group, date(2026, 11, 30), time(9, 0, 0, 0))
            .await;
        fixture
            .session(group, date(2026, 12, 8), time(9, 0, 0, 0))
            .await;
        fixture
            .session(foreign, date(2026, 12, 7), time(9, 0, 0, 0))
            .await;
        fixture.set_status(late, "cancelled").await;

        let found = list(&fixture, &query(date(2026, 12, 1), date(2026, 12, 7))).await;
        assert_eq!(found, vec![first, early, late]);
    }

    #[tokio::test]
    async fn filters_or_inside_and_between() {
        let fixture = SessionFixture::new().await;
        let small = fixture.hall_in(fixture.ctx.branch_id, "Малый").await;
        let morning = fixture.group("Утро", fixture.ctx.branch_id).await;
        let evening = fixture.group("Вечер", fixture.ctx.branch_id).await;
        let day = date(2026, 12, 7);
        let morning_big = fixture.session(morning, day, time(9, 0, 0, 0)).await;
        let morning_small = fixture
            .session_in(morning, day, time(11, 0, 0, 0), small)
            .await;
        let evening_big = fixture.session(evening, day, time(18, 0, 0, 0)).await;
        let coach = fixture.employee("Тренер").await;
        sqlx::query("INSERT INTO group_employees (group_id, employee_id) VALUES ($1, $2)")
            .bind(morning)
            .bind(coach)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO session_employees (session_id, employee_id) VALUES ($1, $2)")
            .bind(evening_big)
            .bind(coach)
            .execute(&fixture.db.pool)
            .await
            .unwrap();

        let all = query(day, day);
        assert_eq!(
            list(
                &fixture,
                &ScheduleQuery {
                    hall_ids: vec![fixture.hall, small],
                    ..all.clone()
                }
            )
            .await,
            vec![morning_big, morning_small, evening_big]
        );
        assert_eq!(
            list(
                &fixture,
                &ScheduleQuery {
                    group_ids: vec![morning],
                    hall_ids: vec![fixture.hall],
                    ..all.clone()
                }
            )
            .await,
            vec![morning_big]
        );
        // тренер — по составу занятия, а не группы
        assert_eq!(
            list(
                &fixture,
                &ScheduleQuery {
                    employee_ids: vec![coach],
                    ..all.clone()
                }
            )
            .await,
            vec![evening_big]
        );
        assert_eq!(
            list(
                &fixture,
                &ScheduleQuery {
                    discipline_ids: vec![DisciplineId::generate()],
                    ..all
                }
            )
            .await,
            Vec::<SessionId>::new()
        );
    }
}
