//! Виджеты расписания — аналог `read/widgets`: раздел настроек «Виджеты расписания» (`DbWidgetListView`) и
//! публичное расписание виджета (`DbPublicScheduleView`).
//!
//! Публичное расписание открывает посетитель без входа в CRM, поэтому оно без контекста сотрудника:
//! организация и филиал определяются по ключу, «сегодня» — момент `Clock` в поясе организации. Выключенные в
//! виджете поля отсекает `CASE` в SQL — они не покидают базу; персональных данных клиентов в ответе нет.

use api::generated::models::{
    PublicScheduleResponse, PublicScheduleSessionSchema, ScheduleCoachSchema,
    ScheduleWidgetDetailResponse, ScheduleWidgetListItem, ScheduleWidgetListResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, GroupId, OrgId, ScheduleWidgetId};
use athletica_core::lang::Lang;
use athletica_core::permissions::UserPermission;
use athletica_core::values::WidgetHorizon;
use i18n::groups::{WIDGET_NOT_FOUND, WIDGET_UNAVAILABLE, WIDGETS_ACCESS_DENIED};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Json;

use crate::session_sql::COACHES_JSON;

/// Виджеты текущего филиала [ctx] по названию; без права `CAN_MANAGE_WIDGETS` — `PERMISSION_DENIED`.
pub async fn widget_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<ScheduleWidgetListResponse, AppError> {
    require_manage_widgets(ctx)?;
    let rows: Vec<(ScheduleWidgetId, String, bool)> = sqlx::query_as(
        "SELECT id, name, enabled FROM schedule_widgets
         WHERE org_id = $1 AND branch_id = $2
         ORDER BY name, id",
    )
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_all(conn)
    .await?;
    let widgets = rows
        .into_iter()
        .map(|(id, name, enabled)| ScheduleWidgetListItem { id, name, enabled })
        .collect();
    Ok(ScheduleWidgetListResponse { widgets })
}

/// Строка карточки виджета.
type DetailRow = (
    String,
    String,
    bool,
    i32,
    bool,
    bool,
    bool,
    Json<Vec<GroupId>>,
);

/// Карточка виджета [id] текущего филиала [ctx]; без права — `PERMISSION_DENIED`, виджета нет —
/// `WIDGET_NOT_FOUND`.
pub async fn widget_detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: ScheduleWidgetId,
) -> Result<ScheduleWidgetDetailResponse, AppError> {
    require_manage_widgets(ctx)?;
    let row: Option<DetailRow> = sqlx::query_as(
        "SELECT w.name, w.public_key, w.enabled, w.horizon_days, w.show_coaches, w.show_hall,
                w.show_disciplines,
                (SELECT COALESCE(jsonb_agg(eg.group_id ORDER BY eg.group_id), '[]'::jsonb)
                   FROM schedule_widget_excluded_groups eg
                  WHERE eg.widget_id = w.id)
         FROM schedule_widgets w
         WHERE w.id = $1 AND w.org_id = $2 AND w.branch_id = $3",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(conn)
    .await?;
    let (
        name,
        public_key,
        enabled,
        horizon_days,
        show_coaches,
        show_hall,
        show_disciplines,
        excluded,
    ) = athletica_core::ensure_some!(row, "WIDGET_NOT_FOUND", WIDGET_NOT_FOUND.get(ctx.lang));
    let horizon = WidgetHorizon::try_from(horizon_days)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("горизонт виджета {id} в БД: {err}")))?;
    Ok(ScheduleWidgetDetailResponse {
        id,
        name,
        public_key,
        enabled,
        horizon,
        show_coaches,
        show_hall,
        show_disciplines,
        excluded_group_ids: excluded.0,
    })
}

/// Параметры публичного расписания (`PublicScheduleQuery`).
#[derive(Debug, Clone)]
pub struct PublicScheduleQuery {
    /// Публичный ключ виджета.
    pub key: String,
    /// Первый запрошенный день; `None` — начало периода показа.
    pub from: Option<Date>,
    /// Последний запрошенный день; `None` — конец периода показа.
    pub to: Option<Date>,
    /// Текущий момент по `Clock`: задаёт «сегодня» организации.
    pub now: Timestamp,
    /// Язык сообщения об ошибке.
    pub lang: Lang,
}

/// Настройки виджета для запроса занятий и границы периода показа: идентификатор, организация, филиал,
/// показ тренеров, зала и дисциплин, сегодня, начало и конец периода.
type WidgetRow = (
    ScheduleWidgetId,
    OrgId,
    BranchId,
    bool,
    bool,
    bool,
    jiff_sqlx::Date,
    jiff_sqlx::Date,
    jiff_sqlx::Date,
);

/// Строка занятия публичного расписания.
#[derive(sqlx::FromRow)]
struct PublicSessionRow {
    /// Дата занятия.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Название группы.
    group_name: String,
    /// Занятие отменено.
    cancelled: bool,
    /// Зал; `None`, если виджет зал не показывает.
    hall: Option<String>,
    /// Дисциплины группы; `None`, если виджет их не показывает.
    disciplines: Option<Json<Vec<String>>>,
    /// Тренеры занятия; `None`, если виджет их не показывает.
    coaches: Option<Json<Vec<ScheduleCoachSchema>>>,
}

/// Публичное расписание виджета по ключу за запрошенный период, обрезанный до периода показа: с понедельника
/// текущей недели до «сегодня» + горизонт. Неизвестный, выключенный, удалённый или перевыпущенный ключ —
/// одна ошибка `WIDGET_UNAVAILABLE`.
pub async fn public_schedule(
    conn: &mut PgConnection,
    query: &PublicScheduleQuery,
) -> Result<PublicScheduleResponse, AppError> {
    let widget: Option<WidgetRow> = sqlx::query_as(
        "SELECT w.id, w.org_id, w.branch_id, w.show_coaches, w.show_hall, w.show_disciplines,
                t.today, date_trunc('week', t.today)::date, t.today + w.horizon_days
         FROM schedule_widgets w
         JOIN organizations o ON o.id = w.org_id
         CROSS JOIN LATERAL (SELECT ($2::timestamptz AT TIME ZONE o.timezone)::date AS today) t
         WHERE w.public_key = $1 AND w.enabled",
    )
    .bind(&query.key)
    .bind(query.now.to_sqlx())
    .fetch_optional(&mut *conn)
    .await?;
    let (id, org_id, branch_id, show_coaches, show_hall, show_disciplines, today, start, end) = athletica_core::ensure_some!(
        widget,
        "WIDGET_UNAVAILABLE",
        WIDGET_UNAVAILABLE.get(query.lang)
    );
    let (today, period_start, period_end) = (today.to_jiff(), start.to_jiff(), end.to_jiff());
    let from = query
        .from
        .map_or(period_start, |from| from.max(period_start));
    let to = query.to.map_or(period_end, |to| to.min(period_end));
    let rows: Vec<PublicSessionRow> = sqlx::query_as(&format!(
        "SELECT s.date, s.start_time, s.end_time, g.name AS group_name,
                s.status = 'cancelled' AS cancelled,
                CASE WHEN $6 THEN h.name END AS hall,
                CASE WHEN $7 THEN
                    (SELECT COALESCE(jsonb_agg(d.name ORDER BY d.name), '[]'::jsonb)
                       FROM group_disciplines gd
                       JOIN disciplines d ON d.id = gd.discipline_id
                      WHERE gd.group_id = s.group_id)
                END AS disciplines,
                CASE WHEN $8 THEN {COACHES_JSON} END AS coaches
         FROM sessions s
         JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id AND g.branch_id = $3 AND g.shown_in_widgets
         JOIN halls h ON h.id = s.hall_id
         WHERE s.org_id = $2 AND s.date BETWEEN $4 AND $5
           AND NOT EXISTS (SELECT 1 FROM schedule_widget_excluded_groups eg
                            WHERE eg.widget_id = $1 AND eg.group_id = s.group_id)
         ORDER BY s.date, s.start_time, g.name, s.id"
    ))
    .bind(id)
    .bind(org_id)
    .bind(branch_id)
    .bind(from.to_sqlx())
    .bind(to.to_sqlx())
    .bind(show_hall)
    .bind(show_disciplines)
    .bind(show_coaches)
    .fetch_all(conn)
    .await?;
    let sessions = rows
        .into_iter()
        .map(|row| PublicScheduleSessionSchema {
            date: row.date.to_jiff().into(),
            start_time: row.start_time.to_jiff().into(),
            end_time: row.end_time.to_jiff().into(),
            group_name: row.group_name,
            hall: row.hall,
            disciplines: row.disciplines.map(|disciplines| disciplines.0),
            coaches: row
                .coaches
                .map(|coaches| coaches.0.into_iter().map(|coach| coach.name).collect()),
            cancelled: row.cancelled,
        })
        .collect();
    Ok(PublicScheduleResponse {
        today: today.into(),
        period_start: period_start.into(),
        period_end: period_end.into(),
        sessions,
    })
}

/// Право на раздел (`requireManageWidgets`): без `CAN_MANAGE_WIDGETS` — `PERMISSION_DENIED`.
fn require_manage_widgets(ctx: &EmployeeCtx) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageWidgets),
        "PERMISSION_DENIED",
        WIDGETS_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use athletica_core::auth::EmployeePermissions;
    use athletica_core::ids::GroupId;
    use jiff::ToSpan;
    use jiff::civil::{date, time};

    use super::*;
    use crate::testing::SessionFixture;

    /// Начало периода показа при «сегодня» 26 ноября 2026 (четверг) — понедельник 23 ноября.
    const PERIOD_START: Date = date(2026, 11, 23);
    /// Конец периода показа при горизонте 30 дней.
    const PERIOD_END: Date = date(2026, 12, 26);
    /// «Сегодня» во Владивостоке в момент [`moment`].
    const TODAY: Date = date(2026, 11, 26);

    /// 20:00 UTC 25 ноября — уже 26 ноября во Владивостоке (UTC+10).
    fn moment() -> Timestamp {
        "2026-11-25T20:00:00Z".parse().unwrap()
    }

    /// Фикстура занятий в поясе Владивостока с правом на виджеты у сотрудника.
    async fn fixture() -> SessionFixture {
        let mut fixture = SessionFixture::new().await;
        sqlx::query("UPDATE organizations SET timezone = 'Asia/Vladivostok' WHERE id = $1")
            .bind(fixture.ctx.org_id)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        fixture.ctx.employee.permissions = EmployeePermissions {
            granted: HashSet::from([UserPermission::CanManageWidgets]),
            ..EmployeePermissions::default()
        };
        fixture
    }

    /// Настройки тестового виджета: показ, горизонт, тренеры, зал, дисциплины, исключённые группы.
    struct Widget {
        enabled: bool,
        horizon: i32,
        show_coaches: bool,
        show_hall: bool,
        show_disciplines: bool,
        excluded: Vec<GroupId>,
    }

    impl Default for Widget {
        fn default() -> Self {
            Self {
                enabled: true,
                horizon: 30,
                show_coaches: false,
                show_hall: true,
                show_disciplines: true,
                excluded: Vec::new(),
            }
        }
    }

    /// Записывает виджет [widget] с названием [name] в филиал [branch_id]; возвращает идентификатор и ключ.
    async fn insert_widget(
        fixture: &SessionFixture,
        branch_id: BranchId,
        name: &str,
        widget: Widget,
    ) -> (ScheduleWidgetId, String) {
        let id = ScheduleWidgetId::generate();
        let key = format!("key-{id}");
        sqlx::query(
            "INSERT INTO schedule_widgets (id, org_id, branch_id, name, public_key, enabled, horizon_days,
                                           show_coaches, show_hall, show_disciplines)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(id)
        .bind(fixture.ctx.org_id)
        .bind(branch_id)
        .bind(name)
        .bind(&key)
        .bind(widget.enabled)
        .bind(widget.horizon)
        .bind(widget.show_coaches)
        .bind(widget.show_hall)
        .bind(widget.show_disciplines)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        for group in widget.excluded {
            sqlx::query(
                "INSERT INTO schedule_widget_excluded_groups (widget_id, group_id) VALUES ($1, $2)",
            )
            .bind(id)
            .bind(group)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        }
        (id, key)
    }

    async fn widget(fixture: &SessionFixture, widget: Widget) -> String {
        insert_widget(fixture, fixture.ctx.branch_id, "Сайт", widget)
            .await
            .1
    }

    async fn schedule(
        fixture: &SessionFixture,
        key: &str,
        from: Option<Date>,
        to: Option<Date>,
    ) -> Result<PublicScheduleResponse, AppError> {
        let query = PublicScheduleQuery {
            key: key.to_owned(),
            from,
            to,
            now: moment(),
            lang: Lang::Ru,
        };
        let mut conn = fixture.db.pool.acquire().await.unwrap();
        public_schedule(&mut conn, &query).await
    }

    fn dates(response: &PublicScheduleResponse) -> Vec<Date> {
        response.sessions.iter().map(|s| s.date.0).collect()
    }

    #[tokio::test]
    async fn period_starts_on_monday_of_org_today_and_ends_at_horizon() {
        let fixture = fixture().await;
        let group = fixture.group("Взрослые", fixture.ctx.branch_id).await;
        for day in [
            date(2026, 11, 22),
            PERIOD_START,
            PERIOD_END,
            date(2026, 12, 27),
        ] {
            fixture.session(group, day, time(10, 0, 0, 0)).await;
        }
        let key = widget(&fixture, Widget::default()).await;

        let result = schedule(&fixture, &key, None, None).await.unwrap();
        assert_eq!(result.today.0, TODAY);
        assert_eq!(result.period_start.0, PERIOD_START);
        assert_eq!(result.period_end.0, PERIOD_END);
        assert_eq!(dates(&result), vec![PERIOD_START, PERIOD_END]);
    }

    #[tokio::test]
    async fn requested_period_is_cut_to_shown_period() {
        let fixture = fixture().await;
        let group = fixture.group("Взрослые", fixture.ctx.branch_id).await;
        for day in [
            date(2026, 11, 16),
            PERIOD_START,
            date(2026, 11, 30),
            date(2027, 1, 4),
        ] {
            fixture.session(group, day, time(10, 0, 0, 0)).await;
        }
        let key = widget(&fixture, Widget::default()).await;

        let before = schedule(
            &fixture,
            &key,
            Some(date(2026, 11, 16)),
            Some(date(2026, 11, 29)),
        )
        .await
        .unwrap();
        assert_eq!(dates(&before), vec![PERIOD_START]);
        let beyond = schedule(
            &fixture,
            &key,
            Some(date(2027, 1, 1)),
            Some(date(2027, 1, 7)),
        )
        .await
        .unwrap();
        assert!(beyond.sessions.is_empty());
    }

    #[tokio::test]
    async fn excluded_hidden_and_other_branch_groups_are_not_shown() {
        let fixture = fixture().await;
        let branch = fixture.ctx.branch_id;
        let adults = fixture.group("Взрослые", branch).await;
        let kids = fixture.group("Дети", branch).await;
        let hidden = fixture.group("Тестовая", branch).await;
        sqlx::query("UPDATE groups SET shown_in_widgets = false WHERE id = $1")
            .bind(hidden)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        for group in [adults, kids, hidden] {
            fixture.session(group, TODAY, time(10, 0, 0, 0)).await;
        }
        let north = fixture.branch("Север").await;
        let north_hall = fixture.hall_in(north, "Северный").await;
        let northern = fixture.group("Северные", north).await;
        fixture
            .session_in(northern, TODAY, time(10, 0, 0, 0), north_hall)
            .await;
        let site = widget(&fixture, Widget::default()).await;
        let kids_only = widget(
            &fixture,
            Widget {
                excluded: vec![adults],
                ..Widget::default()
            },
        )
        .await;

        let names = |response: PublicScheduleResponse| -> Vec<String> {
            response
                .sessions
                .into_iter()
                .map(|s| s.group_name)
                .collect()
        };
        assert_eq!(
            names(schedule(&fixture, &site, None, None).await.unwrap()),
            ["Взрослые", "Дети"]
        );
        assert_eq!(
            names(schedule(&fixture, &kids_only, None, None).await.unwrap()),
            ["Дети"]
        );
        sqlx::query("UPDATE groups SET shown_in_widgets = true WHERE id = $1")
            .bind(hidden)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        assert_eq!(
            names(schedule(&fixture, &site, None, None).await.unwrap()),
            ["Взрослые", "Дети", "Тестовая"]
        );
    }

    #[tokio::test]
    async fn cancelled_session_stays_marked() {
        let fixture = fixture().await;
        let group = fixture.group("Взрослые", fixture.ctx.branch_id).await;
        let cancelled = fixture.session(group, TODAY, time(10, 0, 0, 0)).await;
        fixture.set_status(cancelled, "cancelled").await;
        fixture
            .session(
                group,
                TODAY.checked_add(1.day()).unwrap(),
                time(10, 0, 0, 0),
            )
            .await;
        let key = widget(&fixture, Widget::default()).await;

        let result = schedule(&fixture, &key, None, None).await.unwrap();
        let flags: Vec<bool> = result.sessions.iter().map(|s| s.cancelled).collect();
        assert_eq!(flags, [true, false]);
    }

    #[tokio::test]
    async fn hidden_fields_are_null_and_coaches_follow_session_override() {
        let fixture = fixture().await;
        let group = fixture.group("Взрослые", fixture.ctx.branch_id).await;
        let yoga = uuid::Uuid::now_v7();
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
        let anna = fixture.employee("Анна").await;
        let boris = fixture.employee("Борис").await;
        sqlx::query("INSERT INTO group_employees (group_id, employee_id) VALUES ($1, $2)")
            .bind(group)
            .bind(anna)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        let session = fixture.session(group, TODAY, time(10, 0, 0, 0)).await;
        sqlx::query("UPDATE sessions SET is_employee_assignment_overridden = true WHERE id = $1")
            .bind(session)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO session_employees (session_id, employee_id) VALUES ($1, $2)")
            .bind(session)
            .bind(boris)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        let by_default = widget(&fixture, Widget::default()).await;
        let everything = widget(
            &fixture,
            Widget {
                show_coaches: true,
                ..Widget::default()
            },
        )
        .await;
        let nothing = widget(
            &fixture,
            Widget {
                show_hall: false,
                show_disciplines: false,
                ..Widget::default()
            },
        )
        .await;

        let card = |response: PublicScheduleResponse| response.sessions.into_iter().next().unwrap();
        let default_card = card(schedule(&fixture, &by_default, None, None).await.unwrap());
        assert_eq!(default_card.coaches, None);
        assert_eq!(default_card.hall.as_deref(), Some("Большой"));
        assert_eq!(default_card.disciplines, Some(vec!["Йога".to_owned()]));
        let full_card = card(schedule(&fixture, &everything, None, None).await.unwrap());
        assert_eq!(full_card.coaches, Some(vec!["Борис".to_owned()]));
        let bare_card = card(schedule(&fixture, &nothing, None, None).await.unwrap());
        assert_eq!(
            (bare_card.hall, bare_card.disciplines, bare_card.coaches),
            (None, None, None)
        );
    }

    #[tokio::test]
    async fn unknown_disabled_and_deleted_keys_are_equally_unavailable() {
        let fixture = fixture().await;
        let disabled = widget(
            &fixture,
            Widget {
                enabled: false,
                ..Widget::default()
            },
        )
        .await;
        let (deleted_id, deleted) = insert_widget(
            &fixture,
            fixture.ctx.branch_id,
            "Удалённый",
            Widget::default(),
        )
        .await;
        sqlx::query("DELETE FROM schedule_widgets WHERE id = $1")
            .bind(deleted_id)
            .execute(&fixture.db.pool)
            .await
            .unwrap();

        let mut messages = HashSet::new();
        for key in ["unknown-key", disabled.as_str(), deleted.as_str()] {
            let error = schedule(&fixture, key, None, None).await.unwrap_err();
            assert_eq!(error.code(), "WIDGET_UNAVAILABLE");
            messages.insert(error.to_string());
        }
        assert_eq!(
            messages,
            HashSet::from(["WIDGET_UNAVAILABLE: Расписание недоступно".to_owned()])
        );
    }

    #[tokio::test]
    async fn list_and_detail_are_scoped_to_branch_and_need_permission() {
        let fixture = fixture().await;
        let excluded = fixture.group("Взрослые", fixture.ctx.branch_id).await;
        let (site, key) = insert_widget(
            &fixture,
            fixture.ctx.branch_id,
            "Сайт",
            Widget {
                enabled: false,
                horizon: 7,
                show_coaches: true,
                excluded: vec![excluded],
                ..Widget::default()
            },
        )
        .await;
        let (vk, _) = insert_widget(
            &fixture,
            fixture.ctx.branch_id,
            "ВКонтакте",
            Widget::default(),
        )
        .await;
        let north = fixture.branch("Север").await;
        let (northern, _) = insert_widget(&fixture, north, "Северный", Widget::default()).await;
        let mut conn = fixture.db.pool.acquire().await.unwrap();

        let list = widget_list(&fixture.ctx, &mut conn).await.unwrap();
        assert_eq!(
            list.widgets,
            vec![
                ScheduleWidgetListItem {
                    id: vk,
                    name: "ВКонтакте".into(),
                    enabled: true
                },
                ScheduleWidgetListItem {
                    id: site,
                    name: "Сайт".into(),
                    enabled: false
                },
            ]
        );
        let detail = widget_detail(&fixture.ctx, &mut conn, site).await.unwrap();
        assert_eq!(
            detail,
            ScheduleWidgetDetailResponse {
                id: site,
                name: "Сайт".into(),
                public_key: key,
                enabled: false,
                horizon: WidgetHorizon::try_from(7).unwrap(),
                show_coaches: true,
                show_hall: true,
                show_disciplines: true,
                excluded_group_ids: vec![excluded],
            }
        );
        let error = widget_detail(&fixture.ctx, &mut conn, northern)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "WIDGET_NOT_FOUND");

        let clerk = EmployeeCtx {
            employee: athletica_core::auth::EmployeeActor {
                permissions: EmployeePermissions::default(),
                ..fixture.ctx.employee.clone()
            },
            ..fixture.ctx.clone()
        };
        let error = widget_list(&clerk, &mut conn).await.unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        let error = widget_detail(&clerk, &mut conn, site).await.unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
    }
}
