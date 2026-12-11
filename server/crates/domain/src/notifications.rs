//! Уведомления сотрудникам — аналог `domain/notifications` (`Notifications`, `DbNotification(s)`,
//! `NotificationContent`, `NotificationSubject`): запись нового уведомления, уведомления текущего сотрудника,
//! отметка о прочтении.
//!
//! `notifications.content` — JSON с дискриминатором `kind`. Для прежних видов формат Kotlin закреплён
//! эталонами в `testdata/notifications`.

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BusinessProcessRunId, ClientId, EmployeeId, GroupId, MembershipId, NotificationId,
};
use athletica_core::lang::Lang;
use athletica_core::time::LocalDate;
use i18n::notifications as texts;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

/// Содержимое уведомления: что произошло и с какими параметрами — снимок на момент события.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum NotificationContent {
    /// Подтверждён адрес почты — `EmailConfirmed`.
    EmailConfirmed {
        /// Подтверждённый адрес.
        email: String,
    },
    /// Изменено расписание группы — `GroupScheduleChanged`.
    GroupScheduleChanged {
        /// Группа, расписание которой изменено.
        group_id: GroupId,
        /// Название группы на момент изменения.
        group_name: String,
        /// Дата, с которой действует новое расписание.
        effective_from: LocalDate,
        /// Имя сотрудника, изменившего расписание.
        changed_by_name: String,
    },
    /// Абонемент клиента «к закрытию», а режим закрытия не закроет его сам — `MembershipClosePending`.
    MembershipClosePending {
        /// Клиент-владелец абонемента.
        client_id: ClientId,
        /// Абонемент «к закрытию».
        membership_id: MembershipId,
        /// Название абонемента на момент уведомления.
        membership_name: String,
    },
    /// Долг организации дошёл до порога после списания за вход в кабинет — `ClientAppLoginSuspended`.
    ClientAppLoginSuspended,
    /// Предметное уведомление с текстом из блока бизнес-процесса.
    BusinessProcessMessage {
        /// Подготовленный заголовок.
        title: String,
        /// Подготовленный текст.
        body: String,
    },
    /// Окончательный отказ бизнес-процесса.
    BusinessProcessFailed {
        /// Запуск, доступный в истории процессов.
        run_id: BusinessProcessRunId,
        /// Публичный код отказа.
        error_code: String,
        /// Безопасное пользовательское объяснение по-русски.
        explanation_ru: String,
        /// Безопасное пользовательское объяснение по-английски.
        explanation_en: String,
    },
}

/// Объект уведомления, по которому клиент строит ссылку.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationSubject {
    /// Ссылаться не на что.
    None,
    /// Группа.
    Group(GroupId),
    /// Клиент.
    Client(ClientId),
    /// Запуск бизнес-процесса.
    BusinessProcessRun(BusinessProcessRunId),
}

impl NotificationContent {
    /// Объект уведомления.
    pub fn subject(&self) -> NotificationSubject {
        match self {
            Self::EmailConfirmed { .. }
            | Self::ClientAppLoginSuspended
            | Self::BusinessProcessMessage { .. } => NotificationSubject::None,
            Self::GroupScheduleChanged { group_id, .. } => NotificationSubject::Group(*group_id),
            Self::MembershipClosePending { client_id, .. } => {
                NotificationSubject::Client(*client_id)
            }
            Self::BusinessProcessFailed { run_id, .. } => {
                NotificationSubject::BusinessProcessRun(*run_id)
            }
        }
    }

    /// Заголовок на языке [lang].
    pub fn title(&self, lang: Lang) -> String {
        match self {
            Self::EmailConfirmed { .. } => texts::EMAIL_CONFIRMED_TITLE.get(lang).to_owned(),
            Self::GroupScheduleChanged { group_name, .. } => {
                texts::group_schedule_changed_title(lang, group_name)
            }
            Self::MembershipClosePending {
                membership_name, ..
            } => texts::membership_close_pending_title(lang, membership_name),
            Self::ClientAppLoginSuspended => {
                texts::CLIENT_APP_LOGIN_SUSPENDED_TITLE.get(lang).to_owned()
            }
            Self::BusinessProcessMessage { title, .. } => title.clone(),
            Self::BusinessProcessFailed { .. } => {
                texts::BUSINESS_PROCESS_FAILED_TITLE.get(lang).to_owned()
            }
        }
    }

    /// Текст на языке [lang].
    pub fn body(&self, lang: Lang) -> String {
        match self {
            Self::EmailConfirmed { email } => texts::email_confirmed_body(lang, email),
            Self::GroupScheduleChanged {
                effective_from,
                changed_by_name,
                ..
            } => texts::group_schedule_changed_body(lang, effective_from.0, changed_by_name),
            Self::MembershipClosePending { .. } => {
                texts::MEMBERSHIP_CLOSE_PENDING_BODY.get(lang).to_owned()
            }
            Self::ClientAppLoginSuspended => {
                texts::CLIENT_APP_LOGIN_SUSPENDED_BODY.get(lang).to_owned()
            }
            Self::BusinessProcessMessage { body, .. } => body.clone(),
            Self::BusinessProcessFailed {
                error_code,
                explanation_ru,
                explanation_en,
                ..
            } => texts::business_process_failed_body(
                lang,
                error_code,
                match lang {
                    Lang::Ru => explanation_ru,
                    Lang::En => explanation_en,
                },
            ),
        }
    }
}

/// Уведомление текущего сотрудника, как его читает [`of`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// Идентификатор.
    pub id: NotificationId,
    /// Содержимое.
    pub content: NotificationContent,
    /// Прочитано ли сотрудником.
    pub is_read: bool,
    /// Момент создания.
    pub created_at: Timestamp,
}

/// Записывает новое уведомление [content] организации [actor] в момент [now] для получателей [recipients] и
/// возвращает его идентификатор. Пустой список пропускает рассылку, а для предметного сообщения БП
/// требуется ровно один получатель. Уведомления БП проверяют доступность адресатов и принадлежность
/// связанного запуска организации. Право управления у получателей отказа проверяет вызывающий.
pub async fn send(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    content: &NotificationContent,
    recipients: &[EmployeeId],
    now: Timestamp,
) -> Result<NotificationId, AppError> {
    let id = NotificationId::generate();
    if matches!(content, NotificationContent::BusinessProcessMessage { .. }) {
        athletica_core::ensure!(
            recipients.len() == 1,
            "BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE",
            texts::BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE.get(actor.lang())
        );
    }
    if recipients.is_empty() {
        return Ok(id);
    }
    if let NotificationContent::BusinessProcessFailed { run_id, .. } = content {
        let run: Option<BusinessProcessRunId> = sqlx::query_scalar(
            "SELECT id FROM business_process_runs WHERE org_id = $1 AND id = $2 FOR KEY SHARE",
        )
        .bind(actor.org_id())
        .bind(run_id)
        .fetch_optional(&mut *tx)
        .await?;
        athletica_core::ensure!(
            run.is_some(),
            "BUSINESS_PROCESS_RUN_NOT_FOUND",
            texts::BUSINESS_PROCESS_RUN_NOT_FOUND.get(actor.lang())
        );
    }
    let recipient_ids: Vec<Uuid> = recipients.iter().map(|it| it.0).collect();
    if matches!(
        content,
        NotificationContent::BusinessProcessMessage { .. }
            | NotificationContent::BusinessProcessFailed { .. }
    ) {
        let active: Vec<EmployeeId> = sqlx::query_scalar(
            "SELECT id FROM employees
             WHERE org_id = $1 AND id = ANY($2) AND user_id IS NOT NULL AND blocked_at IS NULL
             ORDER BY id FOR SHARE",
        )
        .bind(actor.org_id())
        .bind(&recipient_ids)
        .fetch_all(&mut *tx)
        .await?;
        athletica_core::ensure!(
            active.len() == recipients.len(),
            "BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE",
            texts::BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE.get(actor.lang())
        );
    }
    sqlx::query(
        "INSERT INTO notifications (id, org_id, content, created_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(actor.org_id())
    .bind(Json(content))
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO notification_recipients (notification_id, employee_id)
         SELECT $1, e FROM unnest($2::uuid[]) AS e",
    )
    .bind(id)
    .bind(recipient_ids)
    .execute(tx)
    .await?;
    Ok(id)
}

/// Не более 50 последних уведомлений сотрудника [ctx] в его организации, новые первыми; [is_read] — фильтр
/// по прочтению, [id] — точный поиск независимо от позиции уведомления в списке.
pub async fn of(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    is_read: Option<bool>,
    id: Option<NotificationId>,
) -> Result<Vec<Notification>, AppError> {
    let rows: Vec<(
        NotificationId,
        Json<NotificationContent>,
        bool,
        jiff_sqlx::Timestamp,
    )> = sqlx::query_as(
        "SELECT n.id, n.content, nr.is_read, n.created_at
         FROM notifications n
         JOIN notification_recipients nr ON nr.notification_id = n.id
         WHERE nr.employee_id = $1 AND n.org_id = $2 AND ($3::boolean IS NULL OR nr.is_read = $3)
           AND ($4::uuid IS NULL OR n.id = $4)
         ORDER BY n.created_at DESC
         LIMIT 50",
    )
    .bind(ctx.employee.id)
    .bind(ctx.org_id)
    .bind(is_read)
    .bind(id)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, Json(content), is_read, created_at)| Notification {
            id,
            content,
            is_read,
            created_at: created_at.to_jiff(),
        })
        .collect())
}

/// Число непрочитанных уведомлений сотрудника [ctx] (`DbNotifications.unreadCount`).
pub async fn unread_count(ctx: &EmployeeCtx, conn: &mut PgConnection) -> Result<i32, AppError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)
         FROM notification_recipients nr
         JOIN notifications n ON n.id = nr.notification_id
         WHERE nr.employee_id = $1 AND n.org_id = $2 AND nr.is_read = false",
    )
    .bind(ctx.employee.id)
    .bind(ctx.org_id)
    .fetch_one(conn)
    .await?;
    Ok(i32::try_from(count).unwrap_or(i32::MAX))
}

/// Отмечает уведомления [ids] прочитанными сотрудником [ctx] в момент [now]; чужие и несуществующие
/// молча пропускаются (`DbNotifications.markAsRead`).
pub async fn mark_as_read(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[NotificationId],
    now: Timestamp,
) -> Result<(), AppError> {
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE notification_recipients nr
         SET is_read = true, read_at = $4
         WHERE nr.notification_id = ANY($1)
           AND nr.employee_id = $2
           AND EXISTS (SELECT 1 FROM notifications n WHERE n.id = nr.notification_id AND n.org_id = $3)",
    )
    .bind(ids.iter().map(|it| it.0).collect::<Vec<Uuid>>())
    .bind(ctx.employee.id)
    .bind(ctx.org_id)
    .bind(now.to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}

/// Отмечает все уведомления сотрудника [ctx] прочитанными в момент [now] (`DbNotifications.markAllAsRead`).
pub async fn mark_all_as_read(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE notification_recipients nr
         SET is_read = true, read_at = $3
         WHERE nr.employee_id = $1
           AND nr.is_read = false
           AND EXISTS (SELECT 1 FROM notifications n WHERE n.id = nr.notification_id AND n.org_id = $2)",
    )
    .bind(ctx.employee.id)
    .bind(ctx.org_id)
    .bind(now.to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::{OrgId, UserId};
    use athletica_core::testing::{TestDb, employee_ctx};
    use jiff::civil::date;
    use serde_json::Value;

    use super::*;

    /// Идентификатор эталона `testdata/notifications` с последней цифрой [n].
    fn id(n: u8) -> Uuid {
        format!("0190a1b2-c3d4-7e5f-8a9b-00000000000{n}")
            .parse()
            .unwrap()
    }

    /// Эталон `notifications.content` вида [kind] — его же разбирает `RustNotificationContentTest` Kotlin.
    fn golden(kind: &str) -> Value {
        let path = format!(
            "{}/testdata/notifications/{kind}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn schedule_changed(group_name: &str) -> NotificationContent {
        NotificationContent::GroupScheduleChanged {
            group_id: GroupId(id(1)),
            group_name: group_name.into(),
            effective_from: LocalDate(date(2026, 10, 12)),
            changed_by_name: "Анна Иванова".into(),
        }
    }

    #[test]
    fn every_kind_matches_kotlin_golden_content() {
        let contents = [
            (
                "email_confirmed",
                NotificationContent::EmailConfirmed {
                    email: "owner@example.com".into(),
                },
            ),
            ("group_schedule_changed", schedule_changed("Йога")),
            (
                "membership_close_pending",
                NotificationContent::MembershipClosePending {
                    client_id: ClientId(id(2)),
                    membership_id: MembershipId(id(3)),
                    membership_name: "8 занятий".into(),
                },
            ),
            (
                "client_app_login_suspended",
                NotificationContent::ClientAppLoginSuspended,
            ),
        ];
        for (kind, content) in contents {
            assert_eq!(
                serde_json::to_value(&content).unwrap(),
                golden(kind),
                "{kind}"
            );
            assert_eq!(
                serde_json::from_value::<NotificationContent>(golden(kind)).unwrap(),
                content,
                "{kind}"
            );
        }
    }

    #[test]
    fn texts_and_subjects_as_in_kotlin() {
        let content = schedule_changed("Йога");
        assert_eq!(content.title(Lang::Ru), "Изменено расписание группы «Йога»");
        assert_eq!(
            content.body(Lang::Ru),
            "Новое расписание действует с 12.10.2026. Автор изменения: Анна Иванова"
        );
        assert_eq!(content.title(Lang::En), "Schedule changed for group “Йога”");
        assert_eq!(
            content.body(Lang::En),
            "The new schedule takes effect on Oct 12, 2026. Changed by Анна Иванова"
        );
        assert_eq!(
            content.subject(),
            NotificationSubject::Group(GroupId(id(1)))
        );
        let suspended = NotificationContent::ClientAppLoginSuspended;
        assert_eq!(
            suspended.title(Lang::Ru),
            "Клиенты не могут войти в кабинет"
        );
        assert_eq!(
            suspended.title(Lang::En),
            "Clients cannot sign in to the portal"
        );
        assert_eq!(suspended.subject(), NotificationSubject::None);
        let pending = NotificationContent::MembershipClosePending {
            client_id: ClientId(id(2)),
            membership_id: MembershipId(id(3)),
            membership_name: "8 занятий".into(),
        };
        assert_eq!(
            pending.title(Lang::Ru),
            "Абонемент «8 занятий» можно закрыть"
        );
        assert_eq!(
            pending.subject(),
            NotificationSubject::Client(ClientId(id(2)))
        );
        let confirmed = NotificationContent::EmailConfirmed {
            email: "a@b.c".into(),
        };
        assert_eq!(confirmed.body(Lang::Ru), "Адрес a@b.c успешно подтверждён.");
        assert_eq!(confirmed.subject(), NotificationSubject::None);
    }

    /// Сотрудник организации [org_id] с логином; контекст — от его имени.
    async fn employee(db: &TestDb, org_id: OrgId) -> EmployeeCtx {
        let ctx = EmployeeCtx {
            user_id: UserId::generate(),
            ..employee_ctx(org_id)
        };
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
            .bind(ctx.user_id)
            .bind(ctx.user_id.to_string())
            .execute(&db.pool)
            .await
            .unwrap();
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    /// Две сотрудницы одной организации и посторонний из другой.
    async fn fixture() -> (TestDb, EmployeeCtx, EmployeeCtx, EmployeeCtx) {
        let db = TestDb::new().await.unwrap();
        let first = db.ctx().await.unwrap();
        db.insert_employee(&first).await.unwrap();
        let second = employee(&db, first.org_id).await;
        let stranger = db.ctx().await.unwrap();
        db.insert_employee(&stranger).await.unwrap();
        (db, first, second, stranger)
    }

    async fn count(db: &TestDb, table: &str) -> i64 {
        sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    async fn notify(
        db: &TestDb,
        ctx: &EmployeeCtx,
        content: &NotificationContent,
    ) -> NotificationId {
        let mut tx = db.pool.begin().await.unwrap();
        let id = send(
            Actor::Employee(ctx),
            &mut tx,
            content,
            &[ctx.employee.id],
            Timestamp::UNIX_EPOCH,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        id
    }

    #[tokio::test]
    async fn send_writes_notification_and_recipients() {
        let (db, first, second, _) = fixture().await;
        let mut tx = db.pool.begin().await.unwrap();
        send(
            Actor::Employee(&first),
            &mut tx,
            &schedule_changed("Йога"),
            &[first.employee.id, second.employee.id],
            Timestamp::UNIX_EPOCH,
        )
        .await
        .unwrap();
        send(
            Actor::Employee(&first),
            &mut tx,
            &schedule_changed("Йога"),
            &[],
            Timestamp::UNIX_EPOCH,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        assert_eq!(
            count(&db, "notifications").await,
            1,
            "без получателей не пишется"
        );
        assert_eq!(count(&db, "notification_recipients").await, 2);
    }

    #[tokio::test]
    async fn recipient_sees_notification_others_do_not() {
        let (db, first, second, stranger) = fixture().await;
        let id = notify(&db, &first, &schedule_changed("Йога")).await;
        let mut conn = db.pool.acquire().await.unwrap();

        let mine = of(&first, &mut conn, None, None).await.unwrap();
        assert_eq!(
            mine,
            vec![Notification {
                id,
                content: schedule_changed("Йога"),
                is_read: false,
                created_at: Timestamp::UNIX_EPOCH,
            }]
        );
        assert_eq!(unread_count(&first, &mut conn).await.unwrap(), 1);
        for other in [&second, &stranger] {
            assert!(
                of(other, &mut conn, None, Some(id))
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(unread_count(other, &mut conn).await.unwrap(), 0);
        }
        let forged = EmployeeCtx {
            org_id: stranger.org_id,
            ..first.clone()
        };
        assert!(
            of(&forged, &mut conn, None, Some(id))
                .await
                .unwrap()
                .is_empty(),
            "уведомление другой организации не видно"
        );
    }

    #[tokio::test]
    async fn recipient_can_find_a_notification_outside_the_recent_list() {
        let (db, first, _, _) = fixture().await;
        let id = notify(&db, &first, &schedule_changed("Йога")).await;
        let mut tx = db.pool.begin().await.unwrap();
        let newer = Timestamp::from_second(1).unwrap();
        for _ in 0..50 {
            send(
                Actor::Employee(&first),
                &mut tx,
                &schedule_changed("Пилатес"),
                &[first.employee.id],
                newer,
            )
            .await
            .unwrap();
        }

        let recent = of(&first, &mut tx, None, None).await.unwrap();
        assert_eq!(recent.len(), 50);
        assert!(recent.iter().all(|notification| notification.id != id));
        let exact = of(&first, &mut tx, None, Some(id)).await.unwrap();
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].id, id);
    }

    #[tokio::test]
    async fn mark_as_read_ignores_other_employees_and_organizations() {
        let (db, first, second, stranger) = fixture().await;
        let id = notify(&db, &first, &schedule_changed("Йога")).await;
        let forged = EmployeeCtx {
            org_id: stranger.org_id,
            ..first.clone()
        };
        let mut tx = db.pool.begin().await.unwrap();
        for other in [&second, &stranger, &forged] {
            mark_as_read(other, &mut tx, &[id], Timestamp::UNIX_EPOCH)
                .await
                .unwrap();
            mark_all_as_read(other, &mut tx, Timestamp::UNIX_EPOCH)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        let mut conn = db.pool.acquire().await.unwrap();
        assert_eq!(unread_count(&first, &mut conn).await.unwrap(), 1);

        let now = Timestamp::from_second(1_000).unwrap();
        mark_as_read(&first, &mut conn, &[id, NotificationId::generate()], now)
            .await
            .unwrap();
        assert!(
            of(&first, &mut conn, Some(false), None)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            of(&first, &mut conn, Some(true), None).await.unwrap().len(),
            1
        );
        let read_at: jiff_sqlx::Timestamp =
            sqlx::query_scalar("SELECT read_at FROM notification_recipients")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(read_at.to_jiff(), now);
    }

    #[tokio::test]
    async fn mark_all_as_read_marks_every_notification_of_employee() {
        let (db, first, _, _) = fixture().await;
        notify(&db, &first, &schedule_changed("Йога")).await;
        notify(&db, &first, &schedule_changed("Пилатес")).await;
        let mut conn = db.pool.acquire().await.unwrap();
        assert_eq!(unread_count(&first, &mut conn).await.unwrap(), 2);

        mark_all_as_read(&first, &mut conn, Timestamp::UNIX_EPOCH)
            .await
            .unwrap();

        assert_eq!(unread_count(&first, &mut conn).await.unwrap(), 0);
    }
}
