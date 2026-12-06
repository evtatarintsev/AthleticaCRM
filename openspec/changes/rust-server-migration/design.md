# Design

## Context

Мотивация — в proposal.md. Текущее состояние, которое определяет подход:

- `server/` — Ktor + R2DBC, ~44 тыс. строк main и ~39 тыс. строк тестов; 43 сгенерированных интерфейса
  `XxxApi` (237 операций) плюс ручные маршруты вне спеки: тестовые хуки (`TestHooksRoutes`), оплата и
  вебхук ЮKassa (`CheckoutRoutes`, `PaymentRoutes`), выгрузки (`routes/export`), multipart-загрузки.
- Код API генерирует собственный эмиттер `typespec/emitters/ktor` (~640 строк TS) с привязками типов
  `typespec/bindings/kotlin.tsp` и golden-тестами.
- Схема — 109 SQL-файлов Liquibase (`includeAll`, алфавитный порядок); номера версий повторяются
  (`0040-…` дважды и т. п.). Директивы Liquibase (`--liquibase formatted`, `--changeset`, `--rollback`,
  `splitStatements`) — SQL-комментарии; preconditions нет; в 5 файлах заголовка нет, в 10 — несколько changeset.
- Пароли — argon2id в формате PHC (`security/PasswordHasher.kt`); JWT — HS256 с claims
  `user_id/org_id/branch_id/employee_id/username/session_id/type`, отдельный конфиг для кабинета.
  Токен сотрудника берётся из `Authorization`, затем из cookie `COOKIE_ACCESS_TOKEN`; токен кабинета —
  наоборот: cookie кабинета, затем `Authorization` (`Application.kt`, `ClientAppAuthRoutes.kt`).
- Ответы на ошибки (`StatusPages`): `DomainError` → 400 `ErrorResponse(code, message)`; `InvalidValue` → 400
  `INVALID_VALUE`; неразбираемое тело, query или multipart → 400 `INVALID_REQUEST`; неизвестный путь → 404
  `NOT_FOUND`; отказ аутентификации, блокировка и отзыв → 401 с телом-текстом `Token expired or invalid`
  (не `ErrorResponse`); прочее → 500 `INTERNAL_ERROR`.
- Локализации — код, а не файлы: `i18n/Messages.kt` (~1200 строк, ключи с `ru`/`en`, шаблоны с
  аргументами, формы множественного числа), `BotMessages.kt`, `Dates.kt`; язык — из `Accept-Language`.
  Справка — markdown в `resources/help/{ru,en}` с `index.json`; политика кабинета — `resources/client-app/`.
- Фоновые процессы стартуют в `Application.module()`: письма, доменные события, сообщения в каналы,
  Telegram polling, а без тестовых хуков ещё абонементы, просроченные журналы, синхронизация расписаний.
- CLI `athletica` (clikt): `serve`, `admin org find|credit|debit`, `admin user` (сброс пароля, ввод
  только интерактивно), `admin seed`, `admin events`; `AdminDi` поднимает только нужные зависимости.
- Стенд e2e: `TestClock` — сдвиг времени в памяти процесса, ставится `/api/test/clock`.
- Адаптеры провайдеров — отдельный пакет `org.athletica.infra`: почта, ЮKassa, SMS.ru, SMS Aero, SMSC,
  Twilio, Telegram Bot API (через HTTP/SOCKS5-прокси из `TELEGRAM_PROXIES`), Telegram Gateway.
- Состояние в памяти процесса: кэши `LocMemCachedOrganizations` и `LocMemCachedOrgBalances` (живут до
  рестарта, сбрасываются только записью через тот же процесс) и троттлинг `EmployeePresence`.
- Префиксы путей не всегда совпадают с разделами: `ProfileApi` и `AuthApi` делят `/api/auth`,
  `ClientAppApi` и `ClientAppAuthApi` — `/api/client-app`.
- Локальная разработка: `dev/nginx/dev.conf` и прокси Vite отправляют `/api` на один порт 8080;
  образы собирает и выкатывает `.github/workflows/docker.yml`.

## Goals / Non-Goals

**Goals:**

- Поведение API, писем, ботов, CLI и тестовых хуков — 1:1 (см. `specs/api-server`).
- Сохранить архитектурные правила проекта (CQS `domain/`/`read/`, умные конструкторы, `Money`, `Clock`,
  ссылки по id, скоуп по `org_id`) и сделать часть из них проверяемой компилятором.
- Инкрементальная пересборка с прогоном теста одного домена — не дольше ~10 с.

**Non-Goals:**

- Изменения API, схемы БД или продуктового поведения в ходе переезда (только отдельными задачами).
- Перенос Kotlin-тестов построчно; Sentry; материализованные проекции; мультивалютность.
- Микрооптимизации производительности сверх того, что даёт смена платформы.

## Decisions

### D1. Strangler по разделам, общая БД, nginx

Rust-сервер — второй контейнер в `deploy/docker-compose.prod.yaml`; `deploy/nginx/prod.conf.template`
отправляет на него `location`-ы переведённого раздела. Раздел переводится целиком (все его `XxxApi`).
Откат раздела — вернуть `location` на Kotlin.
*Альтернативы:* big bang в ветке (месяцы без проверки на стенде); по отдельным маршрутам (мелко,
раздел оказывается в двух реализациях одновременно).
Разделы с общим префиксом (`/api/auth`: Profile — раздел 2, Auth — раздел 9; `/api/client-app`:
ClientApp — раздел 7, ClientAppAuth — раздел 9) маршрутизируются `location`-ами по точным путям, а не
по префиксу; ограничения частоты на путях входа сохраняются. Вместе с путями раздела на Rust
переезжают настройки их `location`: лимиты частоты (`/api/auth/…`, `/api/client-app/auth/…`) и
`proxy_read_timeout 190s` у `/api/assistant/`. Список путей раздела повторяется в
прод-шаблоне nginx и `dev/nginx/dev.conf`; стенд e2e берёт прод-шаблон, его оверлей добавляет только
тестовый хук `/api/test/rs/clock` (D13).

### D2. Расположение и workspace

`server-rs/` рядом с `server/` до переключения. Workspace из шести крейтов, по слоям:

| Крейт | Содержит | Зависит от |
|---|---|---|
| `core` | ID-типы, `Money`, умные конструкторы, `AppError`, `Clock`, `Lang`, контексты запроса, права | — |
| `i18n` | тексты ru/en, шаблоны, множественное число, форматирование дат | `core` |
| `api` | сгенерированные модели, трейты `XxxApi`, роутеры (не редактируется) | `core` |
| `domain` | агрегаты, репозитории, `usecases` | `core`, `i18n` |
| `read` | проекции; возвращают модели `api` | `core`, `i18n`, `api` |
| `server` | реализации `XxxApi`, ручные маршруты, адаптеры провайдеров (`infra`), `AppState`, воркеры, CLI, демо, `main` | все |

`read` не зависит от `domain`, а `domain` — от `api`: правила «read не импортирует domain» и «domain не
знает схем API» держит граф зависимостей. `i18n` вынесен отдельно, потому что тексты меняются часто и не
должны пересобирать `core`. Адаптеры провайдеров (аналог `org.athletica.infra`) — модуль `infra` в
`server`, реализующий трейты из `domain`; переносятся с разделом, который их вызывает (ЮKassa — 5,
каналы доставки кодов — 9, отправка сообщений и почты — 10). Дальнейшее дробление `domain` — только по замерам (см. Open Questions).

### D3. Скорость сборки

- `.cargo/config.toml`: линкер `lld` (Linux — `mold`, если есть), `[profile.dev] debug = "line-tables-only"`,
  зависимости в dev с `opt-level = 1`.
- sqlx без макросов `query!`: `query_as` + `#[derive(FromRow)]`; корректность SQL ловят DB-тесты (D9).
- Тяжёлые derive (serde) сосредоточены в `api`, который меняется только со спекой.
- Без `aws-sdk-*`; `cargo nextest`. Время пересборки замеряется в группе 1 задач и фиксируется в
  `server-rs/README.md`.

### D4. Библиотеки

tokio, axum, tower-http (CORS, trace, compression, catch-panic), sqlx (postgres, uuid, rust_decimal,
runtime tokio), serde/serde_json, jiff (часовые пояса организаций), tracing + tracing-subscriber,
jsonwebtoken, argon2 (читает и пишет PHC-строки текущего формата — смена хешей не нужна), object_store
(S3-совместимое хранилище; выбран пробой в задаче 6.1, см. Open Questions), lettre, reqwest (rustls; `socks` — для `TELEGRAM_PROXIES`), csv, calamine, rust_xlsxwriter, clap (derive),
rpassword (интерактивный ввод пароля в `admin user`), include_dir (справка и политика в бинарнике),
uuid (v7), thiserror, anyhow (только внутри `AppError::Internal`). Sentry не переносится.
LLM-ассистент — свой тонкий клиент на reqwest: протокол OpenAI-совместимых API (OpenAI, DeepSeek,
OpenRouter) и Anthropic Messages, вызов инструментов, сценарная модель стенда; без rig/аналогов Koog.

### D5. Ошибки

Один `AppError` (`thiserror`), повторяющий иерархию: `Domain { code, message }` → 400, `InvalidValue`
→ 400 `INVALID_VALUE`, `InvalidRequest` → 400 `INVALID_REQUEST`, `EmployeeBlocked`/`SessionRevoked` → 401,
`Internal(anyhow::Error)` → 500 `INTERNAL_ERROR` с записью в лог. `IntoResponse` реализован только у него —
аналог `StatusPages`; ответы те же, что перечислены в Context, включая текстовое тело 401.
Отказы экстракторов axum (`JsonRejection`, `QueryRejection`, `MultipartRejection` — по умолчанию 422/400
с телом-текстом) сгенерированные роутеры переводят в `InvalidRequest`; fallback роутера — 404 `NOT_FOUND`.
Макросы `ensure!(cond, code, msg)` / `ensure_some!(opt, code, msg)` вместо `ensure`/`ensureNotNull`.
Ошибки sqlx переводит одна функция на границе хранилища: нарушение ограничения →
`ConstraintViolation(name)` (500), переопределяется `.on_violation("uq_…", || AppError::domain(…))`;
SQLSTATE класса 22 из того же списка, что в `storage/DbError.kt`, → `InvalidValue`.
Паника внутри обработчика → 500 через `CatchPanic`; в не-тестовом коде `unwrap`/`expect` запрещены
clippy (`unwrap_used`, `expect_used`), кроме корня сборки.

### D6. Контекст и транзакции

Context parameters заменяются явными первыми аргументами: `fn rename(ctx: &EmployeeCtx,
tx: &mut PgConnection, …) -> Result<Group, AppError>`. Транзакция открывается в реализации `XxxApi`:
`let mut tx = state.db.begin().await?; …; tx.commit().await?` — при ошибке `?` транзакция откатывается
на drop, как `Database.transaction` на исключении. Без task-local и глобального состояния.
`AppState` (аналог `Di`) собирается в `main` и передаётся роутерам как `Arc<AppState>`; часы — `Arc<dyn Clock>`.

### D7. Слои и абстракции

Остаются: CQS `domain/` (запись через агрегаты) и `read/` (одна проекция — один SQL + `COUNT`, скоуп
по `org_id`, возвращает модели `api`), `usecases`, ссылки между агрегатами только по id, правила
видимости в проекциях. Уходят интерфейсы с единственной реализацией (`XxxView`/`DbXxxView`,
`Clients`/`DbClients`): проекция — функция или struct без трейта; трейт появляется, только когда
нужна подмена (почта, SMS, хранилище, LLM, часы). Аудит — та же модель, функция записи в `domain`.

### D8. Типы-инварианты, `Money`, `Clock`

- Умный конструктор: newtype с приватным полем, `TryFrom<String>` → `AppError::Domain`,
  `#[serde(try_from = "String", into = "String")]` — инвариант проверяется на десериализации, ошибка
  serde даёт 400. ID — newtype над `Uuid` без проверок, свой тип на каждую сущность.
- `Money { minor: i64, currency: Currency }`; `Add`/`Sub` между разными валютами — паника (программная
  ошибка, как `IllegalArgumentException`); на границе с БД — `Money::from_db(Decimal, Currency)` /
  `to_db()`; `formatted()` для UI.
- `trait Clock: Send + Sync { fn now(&self) -> Timestamp }`; `SystemClock`, `TestClock` (сдвиг в
  `AtomicI64`, только вперёд, ошибка `TEST_CLOCK_BACKWARDS`). «Сегодня» — в часовом поясе организации
  через jiff. Проверка `check-clock` переносится: `Timestamp::now()`/`Zoned::now()`/`SystemTime::now()`
  запрещены вне `main`, `TestClock`, `security`, `auth`, кодов входа кабинета и метаданных LLM;
  `now()`/`CURRENT_DATE`/`CURRENT_TIMESTAMP` в SQL крейтов `domain` и `read` — кроме outbox событий и почты.

### D9. Тесты

Переносятся DB-тесты домена и проекций вместе с разделом, в идиомах Rust, не построчно:
`#[sqlx::test]` не подходит: он создаёт пустую базу и прогоняет все миграции в каждом тесте (109 файлов —
секунды на тест) и требует `static Migrator`. Вместо него — своя фикстура в `core` (`test-support`):
база-шаблон `athletica_tpl_<хеш файлов схемы>` создаётся один раз под advisory lock (`nextest` запускает
тест в отдельном процессе), каждый тест получает свою базу `CREATE DATABASE … TEMPLATE` и удаляет её
в конце — тесты параллельны, глобальный truncate не нужен. Postgres — по `TEST_DATABASE_URL`: локально
Postgres из `dev/` compose, в CI — service-контейнер job'а (testcontainers с процессом на тест не нужен).
До переключения шаблон наполняется файлами `server/src/main/resources/db/changelog/changes/*.sql` в
алфавитном порядке (как `includeAll`), каждый файл — одним `sqlx::raw_sql`: директивы Liquibase —
SQL-комментарии, разбирать их не нужно. Контракт страхуют существующие e2e (снимки,
сценарии, fuzz по спеке), которые гоняются на смешанном стенде после каждого раздела.
Вспомогательный конструктор контекста сотрудника (аналог `employeeContext()`) — в `core` под
`#[cfg(any(test, feature = "test-support"))]`.

### D10. Эмиттер `typespec/emitters/axum`

По образцу ktor-эмиттера, с собственными golden-тестами в `mise run typespec-test`:

- привязки `typespec/bindings/rust.tsp` — то же, что `kotlin.tsp`: скаляры спеки → типы `core`
  (ID, `Money`, умные конструкторы, даты jiff);
- модели — `#[derive(Serialize, Deserialize)]`, имена полей как в JSON (`serde(rename_all)`),
  объединения — `enum` с `#[serde(tag = …)]` в соответствии со спекой, необязательные поля — `Option<T>`;
  JSON — как `serverJson`: `None` и значения по умолчанию пишутся в ответ явно (`null`, без
  `skip_serializing_if` — в контрактах клиентов такие поля обязательны), неизвестные поля запроса игнорируются;
- на каждый интерфейс — `pub trait XxxApi: Send + Sync + 'static` с методами
  `fn op(&self, ctx: EmployeeCtx, req: OpRequest) -> impl Future<Output = Result<OpResponse, AppError>> + Send`
  (контекст — по схеме аутентификации операции: сотрудник, профиль клиента, аккаунт клиента или аноним);
- `pub fn xxx_routes<S: XxxApi>(api: Arc<S>) -> Router` — разбор тела/query, извлечение контекста
  через extractor'ы из `server` (передаются трейтом-резолвером), multipart и файловые ответы — так же,
  как их обрабатывает ktor-эмиттер.

Вывод коммитится в `server-rs/crates/api/src/generated/`, CI-job `contracts` сверяет его вместе с
остальными. Ручные маршруты вне спеки (тестовые хуки, вебхук и checkout ЮKassa, выгрузки) пишутся в `server`.
*Альтернатива:* TypeSpec → OpenAPI → progenitor/openapi-generator — тяжёлый неидиоматичный код и
потеря привязок к типам-инвариантам.

### D11. Аутентификация при сосуществовании

С первого раздела Rust проверяет токены Kotlin: тот же `JWT_SECRET`, HS256, те же claims и `type`,
отзыв и блокировка — по той же таблице сессий; кабинет — по своему конфигу. Токен извлекается из тех
же источников и в том же порядке, что в Kotlin (см. Context): веб-клиенты передают его в cookie. Сотрудник загружается из
БД один раз на запрос (как сейчас). Выдача токенов (вход, регистрация, сброс пароля, подтверждение
почты, коды входа кабинета, демо-вход) переезжает отдельным разделом ближе к концу.
Хеши паролей Rust начинает писать уже в разделе 2 (смена пароля в `ProfileApi`, создание сотрудника),
а вход до раздела 9 проверяет Kotlin — совместимость хеша нужна в обе стороны с раздела 2.

### D12. Схема БД и фоновые очереди

До переключения схемой владеет Kotlin/Liquibase: новые миграции пишутся туда, Rust миграции не
запускает. Все воркеры и периодические задачи остаются в Kotlin до последнего раздела; Rust пишет в
outbox доменных событий, писем и сообщений тот же JSON, что Kotlin, — это закрепляет тест формата
на каждый тип события: `payload` с дискриминатором `type` (`@SerialName`) и колонка `event_type` —
простое имя класса, по которому `DomainEventBus` находит обработчики (ошибка в ней молча оставляет
событие без обработчика). При переключении: `sqlx migrate` с одним `0001_baseline.sql`
(схема, снятая `pg_dump --schema-only` с текущего Liquibase и вычищенная от служебных таблиц Liquibase),
воркеры и CLI — в Rust, `serve` снова применяет миграции.

### D13. Тестовые хуки и время стенда

Rust реализует `/api/test/clock` (тот же контракт, тот же `X-Test-Hooks-Token`); оверлей стенда в nginx
публикует его как `/api/test/rs/clock`. Пока реализации сосуществуют, `setDate` в `e2e/support` ставит
время обеим и падает, если любая установка отклонена: время двух процессов не расходится молча; `jobs/run` и `drain` остаются у Kotlin, пока у него воркеры. Перехватчики провайдеров
работают через те же переменные адресов (`TELEGRAM_BOT_API_URL`, `SMSRU_API_URL` и т. д.).

### D14. Локализации

Крейт `i18n` повторяет модель `Messages.kt` кодом, без файлов перевода и макросов:
`pub struct Text { ru: &'static str, en: &'static str }` с `fn get(&self, lang: Lang)`; шаблоны —
функции `fn x(lang: Lang, a: …) -> String` с исчерпывающим `match lang`, так что новый язык не
скомпилируется без всех переводов; `plural(lang, n, forms)` по тем же правилам ru/en; форматирование
дат — как `Dates.kt`. `Lang` из `Accept-Language` извлекается одной функцией в `server` (то же
правило разбора, по умолчанию `RU`) и лежит в контексте запроса. Сообщения ботов, письма и
локализуемые тексты ошибок переносятся вместе с разделом, который их использует. Справка
(`help/{ru,en}`, `index.json`) и политика кабинета переезжают в `server-rs/resources/` и встраиваются
в бинарник через `include_dir`; тест целостности набора статей переносится вместе с `HelpApi`.
*Альтернативы:* fluent / rust-i18n — внешние файлы и макросы, проверка полноты переводов только в
рантайме.

### D15. CLI `admin`

Один бинарник `athletica` (clap derive) с теми же подкомандами, справкой и кодами возврата, что в
спеке `admin-cli`: `serve`, `admin org find|credit|debit`, `admin user` (пароль только интерактивно через
rpassword), `admin seed`, `admin events`. Команды `admin` поднимают только нужные зависимости (без
миграций, воркеров и HTTP-порта) — сборка зависимостей по команде, а не общий `AppState`. CLI и демо
(`demo/`) переезжают в последнем разделе, когда весь домен уже в Rust; до тех пор `admin` выполняет
Kotlin `server/bin/athletica`.

### D16. Проверки и правила кода

`mise run check-rs`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (набор по
умолчанию + `unwrap_used`/`expect_used`), `#![warn(missing_docs)]` с документацией на русском у
публичных элементов, `cargo nextest run`, rust-версия `check-clock`. Задача добавляется в «Mandatory
Checks» `CLAUDE.md` и в CI. Комментарии — только «почему»; `TODO`/`FIXME` допустимы.

### D17. Заморозка Kotlin

В Kotlin — только исправления ошибок. Фича в переведённом разделе — в Rust; в непереведённом — ждёт
или тянет перевод раздела вперёд. Исправление в Kotlin в ещё не переведённом разделе переносится в
Rust вместе с разделом (сценарий e2e, который его ловит, уже есть по правилам проекта).
Kotlin-код переведённого раздела не удаляется до раздела 10: им пользуются воркеры, CLI и демо.
Исправление в переведённом разделе делается в Rust и, если ошибка достижима из воркера, CLI или демо,
повторяется в Kotlin.

### D18. Состояние в памяти процесса

Реализации не видят память друг друга, поэтому данные БД в памяти процесса не кэшируются: в Rust
кэшей нет (организация и баланс читаются запросом), а в Kotlin обёртки `LocMemCachedOrganizations` и
`LocMemCachedOrgBalances` снимаются в `Di.kt` до перевода первого раздела — иначе Kotlin до рестарта
отдаёт пояс, название и баланс организации, изменённые через Rust. Троттлинг `EmployeePresence`
остаётся в каждом процессе своим: худший случай — две записи `last_seen_at` в минуту.

## Порядок разделов

| # | Раздел | Интерфейсы API и прочее |
|---|---|---|
| 0 | Скелет | workspace, `core`, `i18n` (каркас), эмиттер, `AppError`, `Clock`, проверка JWT, контексты, тестовые хуки времени, мигратор-фикстура, Docker, compose, nginx, dev-окружение, снятие кэшей Kotlin, CI, mise |
| 1 | Справочники | Branches, Halls, Disciplines, SportCatalog, LeadSources, AttendanceLabels, CustomFields |
| 2 | Организация и сотрудники | Org, Employees, Roles, Profile, UserDisplaySettings, Audit, Uploads |
| 3 | Клиенты | Clients, ClientNotes, ClientImport, медсправки |
| 4 | Группы и расписание | Groups, Schedule, Sessions, Attendance, Home, ScheduleWidgets, PublicSchedule |
| 5 | Финансы | Finance, Sales, Memberships, Tariffs, CashAccounts, CashArticles, OrgBalance, Payments, Reports, checkout и вебхук ЮKassa, выгрузки |
| 6 | Задачи и коммуникации | Tasks, Notifications, Messaging, Channels |
| 7 | Кабинет клиента | ClientApp, ClientAppAdmin |
| 8 | Ассистент и справка | Assistant, Help |
| 9 | Аутентификация | Auth, ClientAppAuth, демо-вход |
| 10 | Воркеры, CLI, демо, переключение | outbox, почта, сообщения, Telegram polling, периодические задачи, `admin`, `demo`, все тестовые хуки, baseline, удаление Kotlin |

Финансы идут после того, как шаблоны отлажены на четырёх разделах; аутентификация и воркеры — в
конце, потому что сосуществование держится на совместимости токенов и outbox.

## Risks / Trade-offs

- [Расхождение payload outbox между реализациями] → тест формата на каждый тип события; e2e с `drain`
  после каждого раздела.
- [Тонкости JWT/argon2 в другой библиотеке] → в разделе 0 тест: токен и хеш, выданные Kotlin, принимаются
  Rust; обратное направление — хеш в разделе 2, токен в разделе 9.
- [Устаревшие данные в кэше другой реализации] → D18; сценарий спеки «изменение видно другой реализации».
- [Загрузка сотрудника на каждый запрос делается дважды по-разному] → один SQL, повторяющий
  Kotlin-версию, и тест блокировки/отзыва в обеих реализациях через e2e.
- [Время стенда в двух процессах] → D13; после переключения временное правило убирается.
- [Ассистент без Koog: агентный цикл и провайдеры пишем сами] → раздел 8 после основного домена;
  сценарная модель стенда покрывает цикл вызова инструментов.
- [Рост времени сборки по мере переноса] → замер в README после каждого раздела; при превышении цели —
  вынос крупных доменов в отдельные крейты.
- [Рантайм-SQL без проверки компилятором] → DB-тест на каждую проекцию и репозиторий обязателен.
- [Долгая заморозка Kotlin тормозит фичи] → разделы небольшие; фича может потянуть свой раздел вперёд.
- [Схема в двух местах при переключении] → baseline снимается с той же схемы, e2e на чистом стенде
  после переключения.

## Migration Plan

1. Раздел 0 (группы задач 1–4): Rust-контейнер на стенде и в прод-compose, nginx пока ничего на него не отправляет.
2. Разделы 1–9 (группы задач 5–13): перевод раздела → DB-тесты Rust → `mise run e2e` на смешанном стенде → переключение
   `location` в nginx. Откат — вернуть `location` на Kotlin (схема и данные общие).
3. Раздел 10 (группа задач 14): воркеры и CLI в Rust, Kotlin-контейнер выключается; baseline-миграция; удаление
   `server/`, ktor-эмиттера, `kotlin.tsp`; `server-rs/` → `server/`; обновление `CLAUDE.md`, `docs/`,
   `deploy/DEPLOY.md`, CI. Продакшена нет, поэтому baseline применяется к пустой базе.

## Open Questions

- Дробить ли `domain` на несколько крейтов (например, финансы и мессенджинг отдельно) — решается
  замером времени пересборки, на порядок работ не влияет.
- ~~`object_store` или `rust-s3`~~ — решено в задаче 6.1: `object_store` (фича `aws`, TLS rustls/aws-lc-rs) за трейтом
  `FileStorage`. Проба на RustFS из dev compose: обе библиотеки загружают с `Content-Type`/`Content-Disposition` и
  подписывают ссылку на публичный адрес без сети в формате MinIO Java; `object_store` выбран за поддержку, reqwest 0.13
  (у `rust-s3` — 0.12) и ключ без перекодирования; бакет создаётся подписанным им запросом. Подробности —
  `server-rs/README.md`, «Хранилище файлов».
