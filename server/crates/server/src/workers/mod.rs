//! Фоновые и периодические задачи — аналог запуска воркеров в `Application.module()` и тестовых хуков
//! `drainOutbox` / `runJobOnce` (`TestHooksRoutes.kt`).
//!
//! `serve` вызывает [`Workers::start`] (с задачи 14.4 Rust — единственный сервер, решение 20); хуки `drain` и
//! `jobs/run` стенда e2e работают через [`Workers`].
//!
//! Обработчики событий подписываются в [`Workers::new`] (сверка списаний — [`memberships::subscribe`]);
//! периодические задачи — [`Job`] в `jobs` (имя задачи — то же, что в `jobs/run`): `memberships`,
//! `overdue-journals`, `schedule-sync`. Новые очереди — цикл в [`Workers::start`] и шаг в [`Workers::drain`]. Сообщения в каналы и
//! опрос Telegram подключает [`Workers::with_messaging`].

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use domain::mail::Mailbox;
use sqlx::PgPool;
use tokio::task::JoinSet;

mod business_processes;
pub mod events;
pub mod journals;
pub mod mail;
pub mod memberships;
pub mod messages;
pub mod schedules;
pub mod telegram;

use business_processes::ProcessExecutor;
use events::EventBus;
use mail::EmailDispatcher;
use messages::MessageDispatcher;
use telegram::{Supervisor, TelegramPolling};

use crate::smsaero::SmsAeroApi;
use crate::telegram::TelegramBotApi;

/// Шаг фонового цикла: `Ok(true)` запускает следующий шаг без паузы.
pub type StepFuture = Pin<Box<dyn Future<Output = Result<bool, AppError>> + Send>>;

/// Проход периодической задачи.
pub type JobFuture = Pin<Box<dyn Future<Output = Result<(), AppError>> + Send>>;

/// Пауза воркера событий, когда очередь выбрана не полной пачкой.
const EVENTS_PAUSE: Duration = Duration::from_secs(1);
/// Пауза между проходами отправки писем.
const MAIL_PAUSE: Duration = Duration::from_secs(10);
/// Пауза между проходами отправки сообщений в каналы.
const MESSAGES_PAUSE: Duration = Duration::from_secs(5);
/// Лимит дожима вмещает граф из 100 узлов, подтверждения его писем и пустой круг.
const MAX_DRAIN_ROUNDS: usize = 200;

/// Периодическая задача: один проход раз в [`Job::interval`].
pub struct Job {
    /// Имя задачи — оно же в теле `POST /api/test/jobs/run`.
    pub name: &'static str,
    /// Пауза между проходами.
    pub interval: Duration,
    /// Один проход — тот же, что делает цикл.
    pub run: Box<dyn Fn() -> JobFuture + Send + Sync>,
}

/// Фоновые обработчики очередей и периодические задачи.
pub struct Workers {
    /// Пул базы.
    db: PgPool,
    /// Очередь шагов бизнес-процессов.
    processes: ProcessExecutor,
    /// Обработчики доменных событий.
    events: EventBus,
    /// Отправка писем.
    mail: EmailDispatcher,
    /// Периодические задачи.
    jobs: Vec<Job>,
    /// Сообщения в каналы и опрос Telegram; `None` — не подключены ([`Workers::with_messaging`]).
    messaging: Option<Messaging>,
}

/// Воркеры каналов связи.
struct Messaging {
    /// Отправка исходящих сообщений.
    dispatcher: MessageDispatcher,
    /// Опрос Telegram-ботов.
    polling: Arc<TelegramPolling>,
}

impl Workers {
    /// Воркеры над базой [db]; «сейчас» и «сегодня» обработчиков и задач — из [clock], письма уходят через
    /// [mailbox].
    pub fn new(db: PgPool, clock: Arc<dyn Clock>, mailbox: Arc<dyn Mailbox>) -> Self {
        let mut events = EventBus::default();
        memberships::subscribe(&mut events, &db, &clock);
        let jobs = vec![
            memberships::job(&db, &clock),
            journals::job(&db, &clock),
            schedules::job(&db, &clock),
        ];
        Self {
            db,
            processes: ProcessExecutor::new(clock),
            events,
            mail: EmailDispatcher::new(mailbox),
            jobs,
            messaging: None,
        }
    }

    /// Подключает отправку сообщений в каналы (Telegram через [telegram], SMS через [sms_aero]) и опрос
    /// Telegram-ботов; моменты отправки и получения — по часам [clock].
    pub fn with_messaging(
        mut self,
        clock: Arc<dyn Clock>,
        telegram: Arc<TelegramBotApi>,
        sms_aero: SmsAeroApi,
    ) -> Self {
        self.messaging = Some(Messaging {
            dispatcher: MessageDispatcher::new(clock.clone(), telegram.clone(), sms_aero),
            polling: Arc::new(TelegramPolling::new(self.db.clone(), clock, telegram)),
        });
        self
    }

    /// Запускает циклы воркеров: события, бизнес-процессы и письма всегда, сообщения в каналы и опрос Telegram — если подключены
    /// ([`Workers::with_messaging`]), периодические задачи — только при [periodic]
    /// (как в Kotlin: со стендовыми хуками их запускает `jobs/run`, а не таймер). Циклы живут, пока жив
    /// возвращённый [`JoinSet`]: его сброс при завершении процесса их останавливает.
    /// `serve` вызовет это в задаче 14.4 (решение 20).
    pub fn start(self: &Arc<Self>, periodic: bool) -> JoinSet<()> {
        let mut set = JoinSet::new();
        let workers = self.clone();
        spawn_loop(
            &mut set,
            "Воркер доменных событий",
            EVENTS_PAUSE,
            move || {
                let workers = workers.clone();
                Box::pin(async move {
                    Ok(workers.events.process_batch(&workers.db).await? == events::BATCH_SIZE)
                })
            },
        );
        let workers = self.clone();
        spawn_loop(
            &mut set,
            "Исполнитель бизнес-процессов",
            business_processes::PAUSE,
            move || {
                let workers = workers.clone();
                Box::pin(async move { workers.processes.poll(&workers.db).await })
            },
        );
        let workers = self.clone();
        spawn_loop(
            &mut set,
            "Отправка писем",
            MAIL_PAUSE,
            move || {
                let workers = workers.clone();
                Box::pin(async move {
                    Ok(workers.mail.poll_once(&workers.db).await? == mail::SMTP_SLOTS as usize)
                })
            },
        );
        if let Some(messaging) = &self.messaging {
            let workers = self.clone();
            spawn_loop(
                &mut set,
                "Диспетчер сообщений",
                MESSAGES_PAUSE,
                move || {
                    let workers = workers.clone();
                    Box::pin(async move { workers.poll_messages().await.map(|_| false) })
                },
            );
            let supervisor = Arc::new(Supervisor::new(messaging.polling.clone()));
            spawn_loop(
                &mut set,
                "Сверка опросов Telegram",
                telegram::RECONCILE_PAUSE,
                move || {
                    let supervisor = supervisor.clone();
                    Box::pin(async move { supervisor.reconcile().await.map(|()| false) })
                },
            );
        }
        if periodic {
            for (index, job) in self.jobs.iter().enumerate() {
                let workers = self.clone();
                spawn_loop(&mut set, job.name, job.interval, move || {
                    let workers = workers.clone();
                    Box::pin(async move { (workers.jobs[index].run)().await.map(|()| false) })
                });
            }
        }
        set
    }

    /// Синхронно обрабатывает очереди до первого пустого круга. При исчерпании
    /// [`MAX_DRAIN_ROUNDS`] возвращает `TEST_DRAIN_LIMIT`; `POST /api/test/drain`.
    pub async fn drain(&self) -> Result<(), AppError> {
        for _ in 0..MAX_DRAIN_ROUNDS {
            let events = self.events.process_batch(&self.db).await?;
            let process_worked = self.processes.drain_step(&self.db, &self.mail).await?;
            let messages = self.poll_messages().await?;
            if events == 0 && messages == 0 && !process_worked {
                return Ok(());
            }
        }
        Err(AppError::domain(
            "TEST_DRAIN_LIMIT",
            "Достигнут предел обработки очередей. Повторите вызов drain.",
        ))
    }

    /// Одна порция отправки сообщений в каналы; без подключённых каналов — ноль.
    async fn poll_messages(&self) -> Result<usize, AppError> {
        match &self.messaging {
            Some(messaging) => messaging.dispatcher.poll_once(&self.db).await,
            None => Ok(0),
        }
    }

    /// Синхронно выполняет один проход периодической задачи [name]; неизвестное имя — `TEST_JOB_UNKNOWN`.
    /// `POST /api/test/jobs/run`.
    pub async fn run_job_once(&self, name: &str) -> Result<(), AppError> {
        let job = athletica_core::ensure_some!(
            self.jobs.iter().find(|job| job.name == name),
            "TEST_JOB_UNKNOWN",
            format!("Неизвестная фоновая задача: {name}")
        );
        (job.run)().await
    }
}

/// Запускает в [set] бесконечный цикл [name]: шаг [step], затем пауза [pause], если шаг не попросил
/// продолжить сразу. Ошибка и паника шага пишутся в лог и не останавливают цикл — единственная граница, где
/// ошибка не всплывает (как широкий `catch` верхнего цикла в Kotlin).
pub fn spawn_loop(
    set: &mut JoinSet<()>,
    name: &'static str,
    pause: Duration,
    step: impl Fn() -> StepFuture + Send + Sync + 'static,
) {
    set.spawn(async move {
        tracing::info!("{name}: запущен");
        loop {
            // отдельная задача ловит панику шага, как `catch` ловит исключение
            let more = match tokio::spawn(step()).await {
                Ok(Ok(more)) => more,
                Ok(Err(err)) => {
                    tracing::error!("{name}: ошибка в цикле: {err:?}");
                    false
                }
                Err(err) => {
                    tracing::error!("{name}: паника в цикле: {err}");
                    false
                }
            };
            if !more {
                tokio::time::sleep(pause).await;
            }
        }
    });
}

/// Заглушки для тестов воркеров.
#[cfg(test)]
pub(crate) mod testing {
    use std::sync::Mutex;

    use athletica_core::clock::SystemClock;
    use athletica_core::ids::OrgEmailId;
    use domain::mail::{Email, MailFuture};
    use jiff::Timestamp;

    use super::*;

    /// Системные часы для тестов, которым время не важно.
    pub fn clock() -> Arc<dyn Clock> {
        Arc::new(SystemClock)
    }

    /// Часы, переводимые тестом в любую сторону.
    pub struct SettableClock(Mutex<Timestamp>);

    impl SettableClock {
        /// Часы, показывающие [now].
        pub fn new(now: Timestamp) -> Arc<Self> {
            Arc::new(Self(Mutex::new(now)))
        }

        /// Переводит часы на [now].
        pub fn set(&self, now: Timestamp) {
            *self.0.lock().unwrap() = now;
        }
    }

    impl Clock for SettableClock {
        fn now(&self) -> Timestamp {
            *self.0.lock().unwrap()
        }
    }

    /// Ящик, который запоминает письма или, если создан [`StubMailbox::failing`], отказывает.
    #[derive(Default)]
    pub struct StubMailbox {
        /// Отправленные письма.
        sent: Mutex<Vec<Email>>,
        /// Отказывать ли в отправке.
        failing: bool,
    }

    impl StubMailbox {
        /// Ящик, отвечающий на каждую отправку ошибкой «SMTP недоступен».
        pub fn failing() -> Self {
            Self {
                failing: true,
                ..Self::default()
            }
        }

        /// Отправленные письма.
        pub fn sent(&self) -> Vec<Email> {
            self.sent.lock().unwrap().clone()
        }
    }

    impl Mailbox for StubMailbox {
        fn send<'a>(&'a self, _: OrgEmailId, email: &'a Email) -> MailFuture<'a> {
            Box::pin(async move {
                if self.failing {
                    return Err(anyhow::anyhow!("SMTP недоступен").into());
                }
                self.sent.lock().unwrap().push(email.clone());
                Ok(())
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use athletica_core::testing::TestDb;
    use serde_json::json;

    use super::testing::StubMailbox;
    use super::*;

    #[tokio::test]
    async fn loop_survives_errors_and_panics_and_stops_with_its_set() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut set = JoinSet::new();
        let counter = calls.clone();
        spawn_loop(&mut set, "тест", Duration::from_millis(5), move || {
            let n = counter.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                match n {
                    0 => Err(AppError::domain("BOOM", "сбой")),
                    1 => panic!("паника шага"),
                    _ => Ok(false),
                }
            })
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(calls.load(Ordering::SeqCst) >= 4);

        drop(set);
        tokio::time::sleep(Duration::from_millis(20)).await;
        let stopped = calls.load(Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(calls.load(Ordering::SeqCst), stopped);
    }

    #[tokio::test]
    async fn full_batch_continues_without_pause() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut set = JoinSet::new();
        let counter = calls.clone();
        spawn_loop(&mut set, "тест", Duration::from_secs(3600), move || {
            let n = counter.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { Ok(n < 3) })
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }

    /// Задача [name], считающая проходы в [calls].
    fn counting_job(name: &'static str, calls: &Arc<AtomicUsize>) -> Job {
        let calls = calls.clone();
        Job {
            name,
            interval: Duration::from_millis(5),
            run: Box::new(move || {
                calls.fetch_add(1, Ordering::SeqCst);
                Box::pin(async { Ok(()) })
            }),
        }
    }

    #[tokio::test]
    async fn jobs_run_on_demand_and_on_timer_only_when_periodic() {
        let db = TestDb::new().await.unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let mut workers = Workers::new(
            db.pool.clone(),
            testing::clock(),
            Arc::new(StubMailbox::default()),
        );
        assert_eq!(
            workers.jobs.iter().map(|it| it.name).collect::<Vec<_>>(),
            ["memberships", "overdue-journals", "schedule-sync"]
        );
        workers.jobs = vec![counting_job("memberships", &calls)];
        let workers = Arc::new(workers);

        workers.run_job_once("memberships").await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let err = workers.run_job_once("nope").await.unwrap_err();
        assert_eq!(err.code(), "TEST_JOB_UNKNOWN");
        assert_eq!(
            err.to_string(),
            "TEST_JOB_UNKNOWN: Неизвестная фоновая задача: nope"
        );

        let set = workers.start(false);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        drop(set);

        let _set = workers.start(true);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(calls.load(Ordering::SeqCst) >= 3);
    }

    #[tokio::test]
    async fn started_workers_process_events_and_letters() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        domain::mail::enqueue(
            &mut conn,
            org,
            &domain::mail::employee_access_email("Анна", "anna@example.com", "pw"),
        )
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO domain_events (id, org_id, event_type, payload) VALUES (uuidv7(), $1, 'GroupCreated', $2)",
        )
        .bind(org)
        .bind(json!({"type": "GroupCreated"}))
        .execute(&mut *conn)
        .await
        .unwrap();
        let mailbox = Arc::new(StubMailbox::default());
        let workers = Arc::new(Workers::new(
            db.pool.clone(),
            testing::clock(),
            mailbox.clone(),
        ));

        let _set = workers.start(false);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(mailbox.sent().len(), 1);
        let pending: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM domain_events WHERE processed_at IS NULL)
                  + (SELECT count(*) FROM org_emails WHERE status = 'PENDING')",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(pending, 0);
    }

    #[tokio::test]
    async fn drain_processes_events_and_letters_until_empty() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        for n in 0..25 {
            domain::mail::enqueue(
                &mut conn,
                org,
                &domain::mail::employee_access_email("Анна", &format!("a{n}@example.com"), "pw"),
            )
            .await
            .unwrap();
        }
        for _ in 0..15 {
            sqlx::query(
                "INSERT INTO domain_events (id, org_id, event_type, payload) VALUES (uuidv7(), $1, 'GroupCreated', $2)",
            )
            .bind(org)
            .bind(json!({"type": "GroupCreated"}))
            .execute(&mut *conn)
            .await
            .unwrap();
        }
        let mailbox = Arc::new(StubMailbox::default());
        let workers = Workers::new(db.pool.clone(), testing::clock(), mailbox.clone());

        workers.drain().await.unwrap();
        assert_eq!(mailbox.sent().len(), 25);
        let processed: i64 =
            sqlx::query_scalar("SELECT count(*) FROM domain_events WHERE processed_at IS NOT NULL")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(processed, 15);
    }

    #[tokio::test]
    async fn drain_stops_on_letters_that_keep_failing() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        domain::mail::enqueue(
            &mut conn,
            org,
            &domain::mail::employee_access_email("Анна", "anna@example.com", "pw"),
        )
        .await
        .unwrap();
        let workers = Workers::new(
            db.pool.clone(),
            testing::clock(),
            Arc::new(StubMailbox::failing()),
        );
        workers.drain().await.unwrap();
        let (status, attempts): (String, i32) =
            sqlx::query_as("SELECT status, attempt_count FROM org_emails")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!((status.as_str(), attempts), ("PENDING", 1));
    }
}
