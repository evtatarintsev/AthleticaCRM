# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Mandatory Checks

Before reporting any task as done that touches `server/` (Rust-сервер, cargo workspace; см. `server/README.md`),
always run from the root:
```bash
export TEST_DATABASE_URL=postgres://athletica:secret@localhost:5433/postgres   # Postgres из dev/ compose
mise run check   # cargo fmt --check, clippy -D warnings, cargo nextest run; включает check-clock и check-ledger-writes
```
DB-тестам нужен `TEST_DATABASE_URL` — пользователь с правом `CREATEDB` (без переменной DB-тесты падают);
тестам хранилища — `TEST_STORAGE_URL` (без него они пропускаются), см. `server/README.md`, «DB-тесты».
Форматирование — `cargo fmt --all` в `server/` (или `mise run format` для всего репозитория).
Never propose changes that fail to compile or violate the linter.

`mise run check-clock` (быстрая проверка отдельно; `check` её включает) держит правило: «сейчас» и «сегодня»
продукта берутся из `Clock` (`athletica_core::clock`; в `AppState` — `state.clock`, на стенде e2e — `TestClock`,
см. `e2e/README.md`): в функцию домена или проекции — аргументом `now`, в SQL — привязанным параметром.
Задача запрещает `Timestamp::now()`, `Zoned::now()`, `SystemTime::now()` вне корня сборки
(`crates/server/src/main.rs`), реализаций часов (`crates/core/src/clock*`), безопасности (каталоги `security/`,
`auth/`, `clientapp/codes/` — сроки токенов, сессий и кодов входа идут по системному времени) и метаданных
сообщений LLM (`assistant/provider/`), а также `now()` / `CURRENT_DATE` / `CURRENT_TIMESTAMP` /
`clock_timestamp()` / `statement_timestamp()` / `transaction_timestamp()` в SQL крейтов `domain` и `read`
(кроме очередей outbox `domain/src/events/outbox.rs`, `domain/src/mail/outbox.rs` и служебной отметки
`channel_bindings.last_inbound_at`).
Технические `created_at` / `updated_at` остаются на `DEFAULT now()` колонки.

`mise run check-ledger-writes` (`check` её включает) держит единственную точку записи главной книги: таблицы
`ledger_postings`, `ledger_transactions`, `ledger_accounts` и хранимый баланс клиента `clients.balance` пишет только
`domain/src/ledger/` (`Ledger`), в том числе в тестах. `clients.balance` — колонка только для чтения: её обновляет
`Ledger` в той же транзакции, что проводки; тестам, которым нужен баланс, данные готовит `Ledger` (см. `docs/ledger.md`,
«Хранимый баланс клиента»).

When touching `crm/web/` (React-фронтенд), additionally run inside `crm/web/`:
```bash
npm run format
npm run check   # typecheck + eslint + prettier --check + vitest
```

When touching `cabinet/web/` (веб-кабинет клиента, см. `cabinet/web/README.md`), additionally run inside `cabinet/web/`:
```bash
npm run format
npm run check   # typecheck + eslint + type-coverage + prettier --check + vitest
```
Правила те же, что у `crm/web/` (раздел «Web Client» ниже).

When touching `cabinet/android/` (Android-кабинет клиента, прототип, см. `cabinet/android/README.md`), additionally run inside `cabinet/android/`:
```bash
./gradlew build ktlintFormat   # JVM-тесты, lint, ktlint; нужен Android SDK (ANDROID_HOME)
```
Каталог `api/generated/` не правится руками: его перегенерирует `mise run generate`.

When touching `cabinet/ios/` (iOS-кабинет клиента, прототип, см. `cabinet/ios/README.md`), additionally run inside `cabinet/ios/` (нужен Xcode, только macOS):
```bash
xcodebuild test -project Cabinet.xcodeproj -scheme Cabinet -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath build
xcrun swift-format lint --strict -r Cabinet CabinetTests
```
Каталог `Cabinet/API/Generated/` не правится руками: его перегенерирует `mise run generate`.

When touching `typespec/` (спека API и эмиттеры, см. `typespec/README.md`), additionally run:
```bash
mise run typespec-test   # golden-тесты эмиттеров
mise run generate        # спека компилируется, код генерируется
```

Схемы запросов и ответов описываются в спеке `typespec/main.tsp`, а не в Rust: модели сервера, трейты `XxxApi`
и роутеры axum (`server/crates/api/src/generated/`) и контракты клиентов генерируются из неё.
После изменения схем или маршрутов поправить спеку, перегенерировать и закоммитить `server/crates/api/src/generated/`,
`crm/web/src/api/generated/`, `cabinet/web/src/api/generated/`, `cabinet/android/.../api/generated/`
и `cabinet/ios/Cabinet/API/Generated/` (CI job `contracts` fails otherwise; мобильные контракты CI пока не сверяет):
```bash
mise run generate   # модели, трейты и роутеры сервера + zod-контракты web и cabinet + клиенты Android и iOS
```

### Environment Variables

Сервер читает конфигурацию из переменных окружения в `Config::from_env` (`server/crates/server/src/config.rs`).
When adding or changing an environment variable there:
1. Add the variable to `deploy/docker-compose.prod.yaml` (under the `server` service's `environment:` block) so it is passed from the host into the container.
2. Add the variable (with a placeholder or example value) to `deploy/.env.prod.example` — this file documents all variables required for a production deployment.
3. Add it to the list in `server/README.md` («Запуск»); a dev value, if one is needed locally, — to `mise.local.toml.example`.

All files must be updated in the same commit as the `config.rs` change.

### End-to-end тесты

Смоук-набор на полном стенде (`e2e/`, см. `e2e/README.md`) в CI не запускается, поэтому прогон — обязанность автора изменения:
- изменён `deploy/docker-compose.prod.yaml`, `deploy/nginx/prod.conf.template`, Dockerfile, аутентификация, почта или загрузка файлов — прогнать `mise run e2e`;
- новый или изменённый use case — сценарий с негативным путём в `e2e/scenarios/` и строка в `e2e/SCENARIOS.md`
  (как писать — `e2e/README.md`, раздел «API-сценарии»); исправление ошибки — сценарий, который её ловит,
  или обновлённый снимок с причиной в коммите. Снимки перезаписываются только явным
  `mise run e2e -- --only-scenarios --update-snapshots`.

When touching `e2e/`, additionally run inside `e2e/`:
```bash
npm run format
npm run check   # typecheck + eslint + prettier --check
```

## Quick Start Commands

### Build and Test
`mise run …` — из корня; `cargo …` — в `server/` (`cd server`). Rust и `cargo-nextest` ставит `mise install`
(версия Rust совпадает с `server/rust-toolchain.toml`); `cargo nextest` виден в шелле с `mise activate`,
иначе — `mise exec -- cargo nextest …`.
```bash
# Проверки сервера: fmt, clippy, все тесты, check-clock, check-ledger-writes
mise run check

# Все тесты сервера
mise run test                              # = cargo nextest run --workspace

# Тесты одного крейта / модуля / теста (фильтр — подстрока имени)
cargo nextest run -p domain
cargo nextest run -p domain branches::tests
cargo nextest run -p read refdata::tests::branches_respect_employee_access

# Быстрая проверка компиляции, включая тесты
cargo check --workspace --all-targets

# Сборка
cargo build

# Форматирование Rust и TypeScript
mise run format

# E2E (из корня): собрать образы, поднять стенд, прогнать Playwright, удалить стенд
mise run e2e
```

### Database and Migrations
- Схема — миграции sqlx в `server/migrations/`, встроенные в бинарник (`athletica_core::schema::MIGRATOR`);
  `serve` применяет их при каждом старте.
- `0001_baseline.sql` заморожена: развёрнутые базы записали её контрольную сумму в `_sqlx_migrations`.
  Изменение схемы — новый файл `server/migrations/NNNN_*.sql` со следующим номером (например, `0002_org_id_indexes.sql`).
- Тесты берут Postgres по `TEST_DATABASE_URL`: каждый тест получает свою базу `CREATE DATABASE … TEMPLATE`
  из шаблона `athletica_tpl_<хеш миграций>` (создаётся один раз на набор миграций) и удаляет её в конце.
  Тесты параллельны, глобальной очистки базы нет.

### Running the Server and CLI
Tooling (Rust, Node 24, Java 25 для Android-кабинета) and tasks live in `mise.toml`; `mise tasks` lists them.
```bash
mise run server              # = cargo run --bin athletica -- serve (порт 8081, dev-nginx шлёт на него /api/)
mise run admin org find ЦР   # = cargo run -q --bin athletica -- admin org find ЦР
mise run admin -- --help
```
Подкоманды, вывод и коды возврата — `docs/cli.md`; переменные окружения — `server/README.md`, «Запуск».

## Project Structure

### Modules
- **server**: сервер API на Rust (axum, sqlx) — общий для CRM и кабинета; cargo workspace из шести крейтов, см. `server/README.md`
- **crm/web**: веб-фронтенд CRM (с лендингом) — TypeScript + React + Vite, отдаётся с `/`, см. `crm/web/README.md`
- **cabinet/web**: веб-кабинет клиента, см. `cabinet/web/README.md`
- **cabinet/android**: Android-кабинет клиента (прототип) — Kotlin + Jetpack Compose, самостоятельный Gradle-проект;
  клиент API генерируется из спеки, см. `cabinet/android/README.md`
- **cabinet/ios**: iOS-кабинет клиента (прототип) — Swift + SwiftUI, `Cabinet.xcodeproj` без сторонних зависимостей;
  клиент API генерируется из спеки, см. `cabinet/ios/README.md`
- **typespec**: спека HTTP API на TypeSpec (`main.tsp`) и собственные эмиттеры (`emitters/`), по которым генерируется код сервера и клиентов, см. `typespec/README.md`
- **e2e**: смоук-тесты Playwright на полном стенде (прод-compose + оверлей), см. `e2e/README.md`
- **dev**: локальное окружение (compose, dev-nginx, сертификаты); **deploy**: всё, что уходит на сервер, в раскладке `/opt/athletica-crm`, см. `deploy/DEPLOY.md`

### Crates in `server/crates/`

Граф зависимостей держит правила слоёв: `read` не видит `domain`, `domain` не видит `api`
(проверка — `cargo tree --depth 1 -p read`, `cargo tree --depth 1 -p domain`).

```
├── core/      # пакет athletica-core (в коде athletica_core): ID-типы, Money, умные конструкторы (values.rs),
│              # AppError и ensure!/ensure_some! (errors.rs), Clock, Lang, контексты запроса и AuthResolver (auth.rs),
│              # права (permissions.rs), миграции (schema.rs), фикстура тестов (testing.rs, фича test-support)
├── i18n/      # тексты ru/en (Text { ru, en }), шаблоны-функции, множественное число, даты; модуль на раздел
├── api/       # src/generated/ — из спеки: модели serde, трейты XxxApi, роутеры xxx_routes() (не редактируются);
│              # src/support.rs — Call, разбор тела, query, path и заголовков, ответы
├── domain/    # агрегаты и их команды, репозитории — свободные функции модулей (by_id, by_ids),
│              # оркестрация команд (бывшие usecases), аудит (audit.rs), outbox событий и писем (events/, mail/),
│              # трейты внешних систем (storage::FileStorage, mail::Mailbox, payments::PaymentGateway, …)
├── read/      # проекции под экраны: функции с одним SQL, возвращают модели api
└── server/    # бинарник athletica:
    ├── src/main.rs          # корень сборки: Config::from_env, пул, AppState, serve / admin
    ├── src/lib.rs           # app(): все роутеры разделов + тестовые хуки
    ├── src/state.rs         # AppState — зависимости обработчиков (db, clock, jwt, хранилище, провайдеры)
    ├── src/config.rs        # переменные окружения
    ├── src/auth/            # JWT, AuthResolver (контексты сотрудника и кабинета), client_profile
    ├── src/http.rs, lang.rs # fallback 404, паника → 500, Accept-Language
    ├── src/<раздел>.rs      # impl XxxApi for AppState (refdata, org, clients, groups, sessions, finance/, …)
    ├── src/workers/         # шина событий, почта, сообщения в каналы, опрос Telegram, периодические задачи
    ├── src/cli/, demo/      # подкоманды admin, наполнение демо-данными
    └── src/<провайдер>.rs   # адаптеры: storage (S3), smtp, yookassa, telegram, smsaero, smsru, assistant/provider
```

Справка и политика кабинета — `server/resources/` (встраиваются в бинарник), миграции — `server/migrations/`.

## Architecture Patterns

### 1. Domain-Driven Design (DDD)
- **Bounded Contexts**: каждый модуль `domain` (clients, employees, groups, …) относительно изолирован
- **Entity IDs**: свой newtype над `Uuid` на каждую сущность (`athletica_core::ids`: `UserId ≠ ClientId`), новый — `XxxId::generate()` (UUIDv7)
- **Aggregates**: структура с приватными полями и `FromRow`; конструктор `new` и копии-изменения (`renamed`) без записи;
  команды `save`/`delete` пишут в БД. Репозиторий — свободные функции модуля (`branches::by_id`), без трейта
- **Traits**: только там, где нужна подмена (`Clock`, `FileStorage`, `Mailbox`, `PaymentGateway`, `VerificationCodeSender`,
  `CallCheck`, `ChatModel`); интерфейсов с единственной реализацией нет
- **Audit**: агрегат сам пишет запись журнала (`domain::audit::log`) в той же транзакции, что и изменение

### 1.1 Чтение: слой `read` (CQS на уровне архитектуры)

Запись идёт через агрегаты в `domain`, чтение — через проекции в `read`.
Кросс-агрегатный запрос не принадлежит ни одному агрегату, поэтому проекции
группируются **по экрану/разделу фронта**, а не по агрегату.

Шаблон — `read/src/refdata.rs` (справочники), с параметрами и страницей — `read::clients::client_list`:

| Элемент | Правило |
|---|---|
| Проекция | функция `async fn(ctx: &EmployeeCtx, conn: &mut PgConnection, …) -> Result<Модель api, AppError>`, без трейта |
| Запрос | один SQL (+ отдельный `COUNT` для пагинации), строки — `query_as` в кортежи или `FromRow`-структуры |
| Вход `XxxQuery` | собственная структура (`ClientListQuery`); нормализация (`limit.clamp`, пустая строка → `None`, маппинг полей сортировки) — работа реализации `XxxApi` в `server` |
| Выход | **модель из `api::generated::models` напрямую** |
| Тест | DB-тест `#[cfg(test)] mod tests` рядом с проекцией (или в `server`, если данные готовят фикстуры `domain`) |

Ограничения слоя:
- `read` **не зависит** от `domain` — ни агрегатов, ни репозиториев; это держит граф крейтов. Только SQL по таблицам.
- Фильтрация, сортировка, пагинация и подстановка имён — **в SQL**.
  Загрузка полного списка ради сборки `HashMap` по id в Rust — ошибка.
- Скоуп по `ctx.org_id` (и `branch_id`, где колонка есть) — обязательная часть каждого запроса.
- Правила видимости на чтение (например `UserPermission::CanViewAllTasks`) живут в проекции, а не в агрегате.
- Проекции кабинета клиента `read::clientapp` принимают `ClientProfileCtx` (данные клиента) или
  `ClientAccountCtx` (приглашения и список профилей аккаунта), а не `EmployeeCtx`; данные
  клиента проверяют подключённый доступ в том же SQL (`athletica_core::auth::CONNECTED_ACCESS_IDS`);
  см. «Клиентский контур» в `docs/ARCHITECTURE_CORE.md`.
- Исключение из «сортировки в SQL»: признак, выведенный общим правилом из `core` (например
  `ActiveStatus` из `athletica_core::subscription` — «заканчивается», «к закрытию»), считается в Rust, а не
  копируется в SQL; сортировать по нему в Rust допустимо только в непостраничной проекции с небольшим ответом
  (состав одной группы — `read::groups::group_roster`). «Сегодня» такая проекция получает аргументом
  (момент `now` от `self.clock.now()` или `today` в `XxxQuery`), а не из `now()` базы — иначе сценарии по дате
  не тестируются.

Собственный row-тип вместо модели `api` заводится только при одном из трёх условий:
1. проекция кормит больше одного представления (список + CSV-экспорт);
2. ответ нельзя собрать одним SQL — например, ссылки на вложения подписывает
   объектное хранилище (`read::tasks::TaskDetailRow` → `TaskDetailResponse` в `server`);
3. часть полей зависит от прав или локали.

Материализованных (событийных) проекций нет и не планируется: чтение идёт
синхронным SQL по таблицам записи. Единственное исключение — хранимый баланс клиента `clients.balance`:
колонка только для чтения, её синхронно обновляет главная книга (`domain::ledger`) в транзакции проводок;
возможно потому, что журнал проводок неизменяем (`docs/ledger.md`, «Хранимый баланс клиента»).

### 2. Ошибки — `Result<_, AppError>`
```rust
fn require_manage_widgets(ctx: &EmployeeCtx) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageWidgets),
        "PERMISSION_DENIED",
        WIDGETS_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

pub async fn by_id(ctx: &EmployeeCtx, tx: &mut PgConnection, id: BranchId) -> Result<Branch, AppError> {
    let branch = by_ids(ctx, tx, &[id]).await?.pop();
    Ok(athletica_core::ensure_some!(branch, "BRANCH_NOT_FOUND", BRANCH_NOT_FOUND.get(ctx.lang)))
}
```

- Один тип `AppError` (`athletica_core::errors`, `thiserror`): `Domain { code, message }` — бизнес-ошибка
  (конструктор `AppError::domain(code, message)`, аналог прежнего `CommonDomainError`), `InvalidValue`,
  `InvalidRequest`, `NotFound`, `Unauthorized`, `EmployeeBlocked`, `SessionRevoked`, `ConstraintViolation`,
  `Internal(anyhow::Error)` — сбой инфраструктуры.
- Ожидаемая ошибка возвращается `Err(AppError::domain(…))` или макросами `ensure!(cond, code, message)` /
  `ensure_some!(option, code, message)`; сообщение — из `i18n` на `ctx.lang`. Паника (`unwrap`, `expect`,
  `panic!`) — не способ сообщить об ошибке: clippy запрещает `unwrap_used`/`expect_used` вне тестов.
- HTTP-ответ на ошибку даёт только `impl IntoResponse for AppError`: `Unauthorized`/`EmployeeBlocked`/
  `SessionRevoked` → 401 с телом-текстом, `Domain` → 400 `ErrorResponse(code, message)`, `InvalidValue` → 400
  `INVALID_VALUE`, `InvalidRequest` (отказ разбора тела, query, multipart) → 400 `INVALID_REQUEST`, `NotFound` → 404,
  `ConstraintViolation` и `Internal` → 500 `INTERNAL_ERROR` с записью в лог; паника обработчика → 500
  (`server/src/http.rs`). Реализация `XxxApi` ошибку не перехватывает, а пробрасывает `?`.
- Перехват ошибки (`match`/`if let Err`, `.ok()`, `unwrap_or…` над `Result`) — только по конкретному варианту и
  только на границах: `IntoResponse`; цикл воркера `spawn_loop` (ошибка и паника шага — в лог) и CLI (ошибка →
  stderr, код 1); вызов инструмента ассистента (`AppError::Domain` → JSON для модели); `TryFrom` умных
  конструкторов (ошибка → ошибка разбора serde → 400); разбор строк импорта (ошибка строки); доставка кода входа
  (`CodeDeliveryError::Undeliverable` → следующий канал); вебхук ЮKassa (`PAYMENT_ALREADY_PROCESSED` → 200).
  Адаптеры библиотек на границе переводят ошибки библиотеки в `AppError`. Глушить ошибки в бизнес-логике запрещено.
- Транзакция откатывается на drop: `?` до `tx.commit()` отменяет всю команду.

### 3. Контекст и транзакция — явные первые аргументы
```rust
impl BranchesApi for AppState {
    async fn update(&self, _: &mut Call, ctx: EmployeeCtx, body: BranchUpdateRequest) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let branch = branches::by_id(&ctx, &mut tx, body.id).await?;
        branch.renamed(body.name).save(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }
}
```

- Функции домена принимают контекст и соединение первыми аргументами: `(ctx: &EmployeeCtx, tx: &mut PgConnection, …)`;
  без task-local и глобального состояния.
- Транзакцию открывает реализация `XxxApi` (`self.db.begin()`), чтение идёт в соединении без транзакции
  (`&mut *self.db.acquire().await?`). Время — `self.clock.now()`, передаётся вниз аргументом.
- Контексты (`athletica_core::auth`): `EmployeeCtx` — сотрудник (организация, филиал, язык, валюта, снимок
  сотрудника с правами); `SystemCtx` — система организации для воркеров (`domain::org::system_ctx`);
  `Actor` — сотрудник или система, где команду выполняют оба; `ClientAccountCtx` / `ClientProfileCtx` — кабинет.

### 4. Request Flow
```
HTTP Request
    ↓
Сгенерированный xxx_routes(api, auth) (api::generated): контекст до разбора тела (401 раньше 400)
    ↓
AuthResolver::employee (server/src/auth) → EmployeeCtx (claims JWT, сотрудник с правами из БД, Accept-Language)
    ↓
разбор тела и query (отказ — 400 INVALID_REQUEST)
    ↓
impl XxxApi for AppState (server/src/<раздел>.rs): нормализация, self.db.begin(), self.clock.now()
    ↓
domain: агрегат / команда (ctx, &mut tx, …) — проверки, SQL, аудит в той же транзакции
    или read: проекция (ctx, &mut conn, …) → модель api
    ↓
tx.commit()
    ↓
HTTP Response (JSON модели или ErrorResponse через IntoResponse for AppError)
```

### 5. Permission Checking
- `EmployeeCtx` holds the acting employee: `ctx.employee: EmployeeActor` (id, owner flag, active flag, `permissions`, `available_branches`)
- Проверка — `ctx.has_permission(UserPermission::CanX)`; владелец организации имеет все права; отзыв сильнее выдачи,
  выдача сильнее ролей (`EmployeePermissions`)
- Доступ к филиалу — `ctx.employee.has_access_to(branch_id)` / `BranchAccess::{All, Selected}`; текущий филиал — `ctx.branch_id`
- The employee is loaded from the database once per request (кэша нет)
- Отказ — `AppError::domain("PERMISSION_DENIED", …)` в домене или проекции

### 6. Audit Logging
- `domain::audit::log(ctx, tx, AuditAction::Update, "branch", id, Some(json!({ … })))` — в той же транзакции, что изменение
- Действия системы — `audit::log_by` с автором «Система»
- Записи — таблица `audit_logs`; журнал действий в CRM читает `read::audit`

## Testing

### Test Organization
- **DB-тесты** — `#[cfg(test)] mod tests` рядом с кодом (агрегат, проекция, реализация `XxxApi`), `#[tokio::test]`;
  интеграционные тесты бинарника и HTTP — `server/crates/server/tests/`
- **Фикстура** — `athletica_core::testing` (фича `test-support` в `[dev-dependencies]`): `TestDb::new()` — своя база
  на тест; `db.ctx()` — организация и пользователь в базе и контекст сотрудника; `employee_ctx(org_id)` — контекст без
  записи в базу; фикстуры разделов — `domain::testing` (`FinanceFixture`, `MembershipFixture`)
- **Эталоны** — `crates/*/tests/fixtures/`, `crates/domain/testdata/` сняты с прежнего Kotlin-сервера и заморожены
  (`server/README.md`, «Эталоны Kotlin»)

### Test Patterns
```rust
#[tokio::test]
async fn other_org_branch_is_not_found() {
    let db = TestDb::new().await.unwrap();
    let ctx = db.ctx().await.unwrap();
    let other = db.ctx().await.unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    let id = BranchId::generate();
    Branch::new(id, name("Центр")).save(&ctx, &mut tx).await.unwrap();

    // ожидаемая ошибка — по коду
    let error = branches::by_id(&other, &mut tx, id).await.unwrap_err();
    assert_eq!(error.code(), "BRANCH_NOT_FOUND");
}

// Контекст с правами / ограниченными филиалами
let mut ctx = db.ctx().await.unwrap();
ctx.employee.permissions = EmployeePermissions {
    granted: HashSet::from([UserPermission::CanManageWidgets]),
    ..EmployeePermissions::default()
};
ctx.employee.available_branches = BranchAccess::Selected(vec![branch_id]);
```

- После ожидаемой ошибки SQL транзакция прервана — дальше новая `db.pool.begin()`.
- Аудит проверяется запросом к `audit_logs`, доменные события — к `domain_events`.

### Running Tests
```bash
mise run check                                   # всё, как в CI
cargo nextest run -p domain                      # один крейт (из server/)
cargo nextest run -p domain branches::tests      # модуль
cargo nextest run -E 'test(/not_found/)'          # по шаблону имени
```

## Key Technical Decisions

### Database Access: sqlx
- **Why**: асинхронный Postgres-драйвер на tokio; без макросов `query!` — `query`/`query_as` + `#[derive(FromRow)]`,
  корректность SQL ловят DB-тесты
- **Pattern**: функции получают `&mut PgConnection`; параметры — позиционные `$1…` и `.bind(value)`
- **Время**: типы jiff через `jiff-sqlx` — `.bind(now.to_sqlx())`, чтение — `jiff_sqlx::Timestamp` и `.to_jiff()`
- **Pooling**: `PgPool` в `AppState.db`

### Cargo workspace
- Шесть крейтов по слоям (выше); пакет ядра — `athletica-core`, потому что `core` занято стандартной библиотекой
- Модели запросов и ответов — сгенерированные из спеки типы `api::generated::models` (не редактируются).
  Логика над ними — функции в `server` (или `read`), а не в моделях
- Сборка: `.cargo/config.toml` (`debug = "line-tables-only"`, зависимости в dev с `opt-level = 1`), замеры —
  `server/README.md`, «Скорость сборки»

### Error Handling Strategy
- **Один тип ошибки** `AppError` (см. «Ошибки — `Result<_, AppError>`»): `Domain` → HTTP 400 с её `code`/`message`;
  `Internal` и непереведённые нарушения ограничений — HTTP 500 `INTERNAL_ERROR`
- **Common errors**: `AppError::domain(code, message)` for 80% of cases
- **Client errors**: HTTP 400 (validation) → 404 (not found) → 409 (conflict)
- **Server errors**: HTTP 500 (log to audit trail)
- Never expose sensitive details in error messages (e.g., no SQL errors)

### Make Illegal States Unrepresentable (Smart Constructor / Parse, Don't Validate)
Если у типа есть инвариант (формат строки, диапазон значения, набор допустимых символов),
он должен проверяться **в момент создания**, а не в каждом callsite.
Этот паттерн известен как **Smart Constructor** (FP-сообщество),
**Parse, Don't Validate** (Alexis King) и **Make Illegal States Unrepresentable** (Yaron Minsky).

Реализация в Rust: newtype с приватным полем, `TryFrom<String>` с ошибкой `AppError::Domain` и
`#[serde(try_from = "String", into = "String")]` — инвариант проверяется уже при разборе тела запроса
(ошибка разбора → 400).

**Пример** — `CustomFieldKey` (`server/crates/core/src/values.rs`):
```rust
/// Машинный ключ кастомного поля: только `[a-z_]+`. Иначе — `INVALID_FIELD_KEY`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CustomFieldKey(String);

impl TryFrom<String> for CustomFieldKey {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let valid = !value.is_empty() && value.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        crate::ensure!(valid, "INVALID_FIELD_KEY", "Ключ поля должен содержать только строчные латинские буквы и символ подчёркивания");
        Ok(Self(value))
    }
}
```

Когда применять: любые «string-обёртки» с непустым множеством запрещённых значений
(machine keys, slugs, формат идентификатора, ограниченные диапазоны).
Для простых тегов-обёрток без инвариантов (Entity ID на UUID v7) проверок не нужно — любой `Uuid` валиден.
Умный конструктор с локализованной ошибкой — `parse(raw, lang)` (`LeadSourceDescription::parse` в `domain::lead_sources`).

### Деньги — только через `Money`

Денежные значения (балансы, суммы операций, цены, корректировки) в коде
представляются исключительно типом `athletica_core::money::Money`.
Использование `f64`, `f32`, `Decimal` или «голых» `i64`/`i32`
для денежных полей запрещено: `f64`/`f32` теряют точность на сложении,
а `i64`/`Decimal` теряют валюту.

`Money` хранит сумму в минорных единицах (`i64`, копейки/центы) и валюту
(`Currency`). Арифметика между разными валютами — программная ошибка
(паника в `Add`/`Sub`); конвертации валют в продукте нет.
Валюта организации задаётся на регистрации и в дальнейшем readonly.

На границе с БД использовать `Money::from_db(decimal, currency)` и
`money.to_db()`; форматирование для UI — `money.formatted()`.
Валюта операции совпадает с валютой организации (`ctx.currency`).

```rust
let amount = Money::new(120_050, Currency::Rub); // 1200,50 ₽
amount.formatted();                              // "1 200,50 ₽"
amount + Money::new(5_000, Currency::Rub);       // ок
amount + Money::new(100, Currency::Usd);         // паника: разные валюты
```

### Ссылки между агрегатами — только по идентификатору

Доменная сущность одного агрегата не должна содержать **объект** другого агрегата —
только его идентификатор (Evans, *DDD*; Vernon, *Implementing DDD*).
Например, автор операции хранится как `EmployeeId`, а не как структура с id и именем сотрудника.

Сборка человекочитаемого представления (имя сотрудника, аватар и т.п.) — задача
**проекции `read` или реализации `XxxApi` в `server`**: загрузить нужное по id и собрать модель ответа.
`domain` ничего не знает про модели запросов и ответов, сериализацию и UI-нужды — крейт не зависит от `api`.

Признаки нарушения: зависимость `domain` от `api` (её не даст граф крейтов), `Serialize`/`Deserialize`
на агрегате ради ответа API, поля-структуры соседних агрегатов в агрегате.

### Нарушения ограничений БД
- Нарушение ограничения (unique, FK, check) в запросе sqlx становится `AppError::ConstraintViolation` — HTTP 500, если не перемаплено.
- Ожидаемое нарушение переводится в доменную ошибку по имени ограничения прямо в запросе:
  `.on_violation("branches_org_name_unique", || AppError::domain(…))` (трейт `OnViolation`). Разбирать ошибки драйвера в `domain` не нужно.
- Значение, которое PostgreSQL отверг как данные (SQLSTATE класса 22 из списка `INPUT_DATA_EXCEPTIONS` в
  `core/src/errors.rs`: длина строки, переполнение числа, неразбираемая дата), становится `InvalidValue` — HTTP 400
  `INVALID_VALUE`: значение пришло от клиента. Прочие ошибки класса 22 (деление на ноль, неизвестный пояс в
  `AT TIME ZONE`) — ошибка запроса, HTTP 500.
- Прочие ошибки драйвера (соединение, синтаксис SQL) — `Internal`, HTTP 500.

## Dependency Injection (Manual)

Located in `server/crates/server/src/state.rs` and `main.rs`:
- **Config**: `Config::from_env()` — все переменные окружения
- **AppState**: пул `PgPool`, `Arc<dyn Clock>` (`SystemClock` или `TestClock` с тестовыми хуками), JWT, хранилище,
  провайдеры, воркеры; собирается в `main` и передаётся роутерам как `Arc<AppState>`
- Команды `admin` поднимают только пул базы — без HTTP-порта, хранилища, миграций и воркеров
- Routes registered in `app()` (`server/crates/server/src/lib.rs`): `routes(&state)` каждого раздела

No DI framework; all wiring is explicit and visible.

## Common Development Tasks

### Adding a New Command (usecase)
1. Логика — функция или метод агрегата в `server/crates/domain/src/<модуль>.rs`: `(ctx, tx, …) -> Result<_, AppError>`
2. DB-тест в `#[cfg(test)] mod tests` того же модуля
3. Описать операцию в спеке `typespec/main.tsp`, выполнить `mise run generate` и реализовать
   новый метод сгенерированного трейта `XxxApi` в `server/crates/server/src/<раздел>.rs`
4. Return the result; expected failures are `AppError::Domain`

Если функция ничего не меняет и только собирает данные — это не команда,
а проекция: см. ниже.

### Adding a New Query (чтение)
1. Функция в `server/crates/read/src/<раздел>.rs`: один SQL, скоуп по `ctx.org_id`; вход — `XxxQuery`, если параметров
   много; возвращает модель из `api::generated::models`
2. Описать операцию в спеке, перегенерировать и в методе `XxxApi` (в `server`) вызвать `read::<раздел>::<функция>`;
   нормализацию запроса делать там же
3. DB-тест в `#[cfg(test)] mod tests` проекции

### Adding a New Domain Aggregate
1. Модуль `server/crates/domain/src/<агрегат>.rs` (подключить в `lib.rs`): структура, `new`, команды, `by_id`
2. Аудит — `audit::log` в командах агрегата, если изменения нужно журналировать
3. Тексты ошибок — модуль раздела в `server/crates/i18n/src/`
4. DB-тесты в `#[cfg(test)] mod tests` модуля

### Modifying Database Schema
1. Новый файл `server/migrations/NNNN_*.sql` со следующим номером; существующие миграции не меняются
2. `serve` применяет его на старте; тестовый шаблон пересоздаётся сам (новый хеш миграций)

### Adding a Permission Check
1. Add the permission to `UserPermission` in the spec (`typespec/main.tsp`) and in `server/crates/core/src/permissions.rs`
   (тип спеки привязан к типу `core` в `typespec/bindings/rust.tsp`), then `mise run generate`
2. Check in the domain layer: `ensure!(ctx.has_permission(UserPermission::CanDoX), "PERMISSION_DENIED", …)`

## Documentation References
- **Server**: `server/README.md` — крейты, перевод раздела, воркеры, хранилище, CLI, DB-тесты, схема базы
- **Ubiquitous Language**: See README.md and `docs/GLOSSARY.md` for domain terms (Client, Group, Discipline, etc.)
- **Architecture Deep Dive**: See `docs/ARCHITECTURE_CORE.md`
- **Use Cases**: See `docs/USECASES_CORE.md` for all 28+ business flows
- **Finance Ledger**: See `docs/ledger.md` for accounting rules
- **Quick Reference**: See `docs/QUICK_REFERENCE.md` for developer cheat sheet
- **CLI**: See `docs/cli.md` for run modes (`serve`) and admin commands (`admin org ...`)

## Code Style & Conventions

### General Principles
- Неизменяемость по умолчанию: `let` без `mut`, где можно; изменение — копией (`renamed(self, …) -> Self`)
- Pass dependencies explicitly (аргументы, `AppState`); no global state
- Prefer pure functions; avoid side effects

### Command Query Separation (CQS) — Method Naming
- **Query** (returns a value, no state change): name as a **noun** describing the result — e.g., `access_token`, `by_id`, `today`, not `make_access_token`
- **Command** (performs an action, returns `()`): name as a **verb** describing the action — e.g., `send_email()`, `branch.save()`

### Request/Response Naming

Не использовать суффикс `DTO` для запросов и ответов: обозначать как `Request`/`Response` или `Schema`.

- `CreateUserDto` → `CreateUserRequest`
- `UserDetailDto` → `UserDetailResponse`
- `PostListItemDto` → `PostListItemSchema`

### REST Route Design

Не использовать path-переменные в REST-роутах. Идентификатор передаётся в `body` запроса.

**Плохо:** `POST /users/<id>/update`  
**Хорошо:** передавать идентификатор в теле запроса.

Для `GET`-запросов параметры передаются в `query`.

### API Design for Frontend

API проектируется под нужды фронтенда: обработчик запроса собирает готовый ответ из доменных сущностей. Логика отображения не просачивается в доменные модели — они остаются независимыми от фронтенда. Сборка ответов для фронта происходит в реализации `XxxApi` (`server`) или в проекции `read`.

### Domain Model Independence from API Schemas

Доменные модели (агрегаты, команды, трейты внешних систем) **не должны** использовать модели
`api::generated::models` — крейт `domain` не зависит от `api`, и граф это держит.

Правило защищает инварианты агрегата и **не распространяется** на `read`:
у проекции инвариантов нет, её единственная задача — отдать то, что нужно экрану,
поэтому она возвращает модели `api` напрямую (см. «Чтение: слой `read`»).

```rust
// domain::profile — собственный тип (документ настроек), без моделей api
pub async fn display_settings(ctx: &EmployeeCtx, conn: &mut PgConnection) -> Result<Option<Value>, AppError>;

// server::org — маппинг в модель ответа
impl UserDisplaySettingsApi for AppState {
    async fn get(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<DisplaySettings, AppError> {
        let stored = profile::display_settings(&ctx, &mut *self.db.acquire().await?).await?;
        display_settings(stored)
    }
}
```

### Iteration
Преобразования — цепочками итераторов (`map`, `filter`, `collect`); побочные эффекты над коллекцией — `for`,
особенно с `?` и `.await` в теле (замыкание `for_each` их не пропускает).

```rust
for branch in branches::by_ids(&ctx, &mut tx, &body.ids).await? {
    branch.delete(&ctx, &mut tx).await?;
}
let ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
```

### Minimize Variable Span
Declare variables as close as possible to their first use (Code Complete, Ch. 10).

### Comments and Documentation
- Inline-комментарии (`//`) — только `TODO`, `FIXME` и редкое «почему», которое не видно из кода; никаких пересказов кода
- All documentation and comments must be in **Russian**
- Каждый тип, функция и модуль — с doc-комментарием (`///`, у модуля — `//!`), объясняющим назначение;
  у публичных элементов его требует `missing_docs` (`[workspace.lints]`, clippy с `-D warnings`)
- Поля структур и варианты enum документируются каждый отдельно, а не в описании типа
- Параметры описываются в тексте ссылками `[param]` (`/// Филиал [id] организации [ctx]; …`), без разделов
  `# Arguments`/`# Returns`
- No commented-out or dead code

### Dependency Injection
Зависимости передаются явно: аргументами функций и полями `AppState` при сборке в `main`. Глобальные
`static`/`OnceLock` с изменяемым состоянием запрещены; ленивые константы (`LazyLock` с regex и т. п.) допустимы.

## Web Client (`crm/web/`, TypeScript)

Строгость держат инструменты (`tsc`, ESLint `strictTypeChecked`, `type-coverage --strict` 100%);
`npm run check` падает на любом нарушении, так же падают Docker-сборка и CI.

- Запрещены `any`, `as` (кроме `as const`), non-null `!`, `@ts-ignore` / `@ts-expect-error` / `@ts-nocheck`.
  `eslint-disable` в коде не действует (`noInlineConfig`) и сам считается ошибкой.
- Исключения — только в конфигурации (`eslint.config.js`, `package.json`) с комментарием о причине,
  и с записью в `crm/web/README.md` («Исключения из строгих правил»).
- Данные извне (ответы API, `JSON.parse`, `localStorage`, search-параметры) декодируются zod-схемой,
  а не приводятся к типу. Ответы API декодирует `api/client.ts` сгенерированными схемами.
- Схемы API не пишутся руками: zod-эмиттер генерирует их из спеки `typespec/main.tsp`
  (`npm run contracts`) в `crm/web/src/api/generated/contracts.ts`. Файл не редактируется: после изменения
  схем или маршрутов на сервере — поправить спеку, перегенерировать и закоммитить.
- Варианты объединений разбираются исчерпывающим `switch` без `default`
  (`switch-exhaustiveness-check`); `ApiError` — только так.
- Ошибки API — значения `ApiResult`, не исключения; в исключение `ApiResult` превращается только
  в `query/apiFailure.ts` для TanStack Query.
- Все видимые строки — из словарей `src/i18n/ru.ts` / `en.ts`; KDoc и комментарии — на русском,
  как в коде сервера.

Типовые приёмы с примерами — в `crm/web/README.md`.

## Known Constraints & Gotchas

1. **Aborted Transaction After SQL Error**: после ошибки SQL (в том числе ожидаемого нарушения ограничения) транзакция
   Postgres прервана — следующий запрос в ней упадёт. Команда должна вернуть ошибку; тест — открыть новую
   транзакцию (`db.pool.begin()`). Продолжить после ошибки строки можно только в точке сохранения (импорт клиентов).

2. **`read` Cannot See `domain`**: проекция не вызовет функцию домена — компилятор не даст. Общее правило для
   записи и чтения кладётся в `core` (`athletica_core::subscription`, `journal_window`), а тесты проекций, которым
   нужны данные из фикстур `domain`, живут в `server`.

3. **Swallowed Errors**: `.ok()`, `let _ =`, `unwrap_or_default()` над `Result` глотают и `AppError::Domain`.
   Перехватывать только конкретный вариант и только на границах из «Ошибки — `Result<_, AppError>`».

4. **FK Constraints on Insert**: If you insert a client with a non-existent org_id, PostgreSQL will reject it. Tests use valid IDs (`db.ctx()` создаёт организацию); production must validate.

5. **Business Time Only via `Clock`**: на стенде e2e часы сдвигаются `TestClock`; `Timestamp::now()` или `now()`
   базы в домене и проекциях ломают сценарии по дате — `check-clock` их ловит.

6. **Permission Checks Are Point-in-Time**: Permissions are loaded once at request start. If permissions change mid-request, the request doesn't see the change. For long-running operations, consider re-checking.

7. **Frozen Baseline**: `server/migrations/0001_baseline.sql` и уже выкаченные миграции не меняются — `serve`
   отвергнет базу с другой контрольной суммой. Только новый файл.

## Future Improvements (Planned)
- Permission caching with TTL (сейчас сотрудник загружается на каждый запрос)
- GraphQL API (alternative to REST)
- Real-time notifications via WebSockets
