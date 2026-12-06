# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Mandatory Checks

Before reporting any task as done, always run inside `server/` (Gradle-проект сервера; в корне Gradle нет):
```bash
./gradlew build
./gradlew ktlintFormat
```
Never propose changes that fail to compile or violate the linter.

When touching `server/`, additionally run from the root:
```bash
mise run check-clock   # бизнес-время только через Di.clock
```
«Сейчас» и «сегодня» продукта берутся из `Di.clock` (на стенде e2e — `TestClock`, см. `e2e/README.md`):
в конструктор или запрос проекции, в SQL — привязанные `:now` / `:today`. Задача запрещает `Clock.System`
вне корней сборки (`Di.kt`, `admin/AdminDi.kt`), `TestClock`, безопасности (`security/`, `domain/auth/`,
`domain/clientapp/codes/` — сроки токенов, сессий и кодов входа идут по системному времени) и метаданных
сообщений LLM, а также `now()` / `CURRENT_DATE` / `CURRENT_TIMESTAMP` в `domain/`, `read/`, `usecases/`
(кроме очередей outbox `domain/events/`, `domain/mail/`). Технические `created_at` / `updated_at`
остаются на `DEFAULT now()` колонки.

When touching `server-rs/` (Rust-сервер, на который раздел за разделом переводится `server/`, см. `server-rs/README.md`
и `openspec/changes/rust-server-migration/`), additionally run from the root:
```bash
mise run check-rs        # cargo fmt --check, clippy -D warnings, nextest; включает check-clock-rs
mise run check-clock-rs  # бизнес-время Rust только через Clock (отдельно — быстрая проверка)
```
DB-тестам нужен `TEST_DATABASE_URL` (см. `server-rs/README.md`, «DB-тесты»). Пока работают оба сервера, схемой
владеет Kotlin/Liquibase (новые миграции — в `server/`), воркеры и CLI — у Kotlin; nginx отправляет на Rust
`location`-ы переведённых разделов. Переключение или откат раздела меняет `deploy/nginx/prod.conf.template` и
`dev/nginx/dev.conf` и требует `mise run e2e` — порядок в `deploy/DEPLOY.md`, раздел 9. Переменные окружения
у `server` и `server-rs` в `deploy/docker-compose.prod.yaml` общие (якорь `&server-env`).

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

Схемы запросов и ответов описываются в спеке `typespec/main.tsp`, а не в Kotlin: модели сервера
(`server/src/main/kotlin/org/athletica/crm/api/generated/models`) и контракты клиентов генерируются из неё.
После изменения схем или маршрутов поправить спеку, перегенерировать и закоммитить `server/.../api/generated/`,
`server-rs/crates/api/src/generated/`, `crm/web/src/api/generated/`, `cabinet/web/src/api/generated/`, `cabinet/android/.../api/generated/`
и `cabinet/ios/Cabinet/API/Generated/` (CI job `contracts` fails otherwise; мобильные контракты CI пока не сверяет):
```bash
mise run generate   # модели сервера (Kotlin и Rust) + zod-контракты web и cabinet + клиенты Android и iOS
```

### Environment Variables

When adding or changing environment variables in `application.conf`:
1. Add the variable to `deploy/docker-compose.prod.yaml` (under the server service's `environment:` block) so it is passed from the host into the container.
2. Add the variable (with a placeholder or example value) to `deploy/.env.prod.example` — this file documents all variables required for a production deployment.

Both files must be updated in the same commit as the `application.conf` change.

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
Gradle-команды выполняются в `server/` (`cd server`); `mise run …` — из корня.
```bash
# Build the server
./gradlew build

# Run all tests
./gradlew test

# Run a single test file
./gradlew test --tests "org.athletica.crm.usecases.ClientListTest"

# Run a single test method
./gradlew test --tests "org.athletica.crm.usecases.ClientListTest.clientList*"

# Compile Kotlin only (fast check)
./gradlew compileKotlin compileTestKotlin

# Clean build (full rebuild)
./gradlew clean build

# Run tests in parallel (faster)
./gradlew test --parallel --max-workers=4

# E2E (из корня): собрать образы, поднять стенд, прогнать Playwright, удалить стенд
mise run e2e
```

### Database and Migrations
- Tests use PostgreSQL TestContainers (`TestPostgres`)
- Database migrations via Liquibase in `server/src/main/resources/db/changelog/`
- No manual migration needed for tests; TestContainers manage DB lifecycle

### Running the Server and CLI
Tooling (Java 25, Node 24) and tasks live in `mise.toml`; `mise tasks` lists them.
```bash
mise run server              # = server/bin/athletica serve
mise run admin org find ЦР   # = server/bin/athletica admin org find ЦР
```
`server/bin/athletica` quietly rebuilds `athletica.jar` and runs it (see `docs/cli.md`).

## Project Structure

### Modules
- **server**: Ktor backend (REST API, database access, business logic) — общий для CRM и кабинета; самостоятельный Gradle-проект
- **server-rs**: Rust-сервер (cargo workspace), на который переводится `server/`; рядом с Kotlin на :8081
  (`mise run server-rs`, оба сервера с фронтендами — `mise run all`), см. `server-rs/README.md`
- **crm/web**: веб-фронтенд CRM (с лендингом) — TypeScript + React + Vite, отдаётся с `/`, см. `crm/web/README.md`
- **cabinet/web**: веб-кабинет клиента, см. `cabinet/web/README.md`
- **cabinet/android**: Android-кабинет клиента (прототип) — Kotlin + Jetpack Compose, самостоятельный Gradle-проект;
  клиент API генерируется из спеки, см. `cabinet/android/README.md`
- **cabinet/ios**: iOS-кабинет клиента (прототип) — Swift + SwiftUI, `Cabinet.xcodeproj` без сторонних зависимостей;
  клиент API генерируется из спеки, см. `cabinet/ios/README.md`
- **typespec**: спека HTTP API на TypeSpec (`main.tsp`) и собственные эмиттеры (`emitters/`), по которым генерируется код сервера и клиентов; переход на spec-first в процессе, см. `typespec/README.md`
- **e2e**: смоук-тесты Playwright на полном стенде (прод-compose + оверлей), см. `e2e/README.md`
- **dev**: локальное окружение (compose, dev-nginx, сертификаты); **deploy**: всё, что уходит на сервер, в раскладке `/opt/athletica-crm`, см. `deploy/DEPLOY.md`

### Key Directories in `server/src/main/kotlin/org/athletica/crm/`

```
├── core/                  # Core types and foundational patterns
│   ├── RequestContext.kt  # HTTP request context (userId, orgId, acting employee)
│   ├── Lang.kt           # Language enum
│   ├── entityids/        # Strongly-typed entity IDs (UserId, ClientId, etc.)
│   ├── permissions/      # Actor interface for permission checks
│   └── errors/           # Domain error types
│
├── domain/                # Domain entities and repositories (DDD bounded contexts)
│   ├── clients/          # Client (participant) domain
│   ├── employees/        # Employee domain (includes EmployeePermissions)
│   ├── discipline/       # Sport/activity types
│   ├── groups/           # Class/course groups
│   ├── ledger/           # Главная книга и шаблоны проводок
│   ├── sales/            # Продажи и позиции
│   ├── orgbalance/       # Organization-level balance
│   ├── audit/            # Audit logging
│   ├── auth/             # Authentication (Users)
│   ├── mail/             # Email services
│   └── org/              # Organization domain
│
├── read/                  # Read-проекции (query-модель) под нужды экранов
│   ├── ReadViews.kt      # Реестр проекций; маршруты принимают его целиком
│   ├── clients/          # ClientListView
│   ├── finance/          # Балансы, история клиента, продажи, журнал и ДДС
│   ├── groups/           # GroupListView, GroupDetailView
│   ├── tasks/            # TaskListView, TaskDetailView
│   ├── home/             # TodayScheduleView
│   └── uploads/          # UploadRow — метаданные файлов для проекций
│
├── usecases/              # Оркестрация команд (только запись)
│   ├── auth/             # Login, signup, password change
│   ├── clients/          # Client operations (import, add to group, etc.)
│   ├── sessions/         # Session commands
│   └── messaging/        # Messaging commands
│
├── api/generated/         # Из спеки: модели, интерфейсы XxxApi и Route.xxxRoutes() (не редактируются)
├── routes/                # Реализации сгенерированных XxxApi
│   ├── EmployeeContexts.kt  # contextFromRequest(), язык и IP запроса
│   ├── AuthRoutes.kt
│   ├── ClientsRoutes.kt
│   └── [domain]Routes.kt   # One per domain
│
├── security/              # JWT, password hashing
├── storage/               # Database access (R2DBC), MinIO
├── i18n/                  # Internationalization
├── Di.kt                  # Dependency injection setup
└── Application.kt         # Ktor app configuration
```

## Architecture Patterns

### 1. Domain-Driven Design (DDD)
- **Bounded Contexts**: Each domain (clients, employees, groups) is relatively isolated
- **Entity IDs**: Strongly-typed IDs prevent mixing up IDs (UserId ≠ ClientId)
- **Repositories**: `DbClients`, `DbEmployees`, etc. abstract database access
- **Audit**: Business changes logged through `AuditLog` interfaces (decoupled from persistence)

### 1.1 Чтение: слой `read/` (CQS на уровне архитектуры)

Запись идёт через агрегаты в `domain/`, чтение — через проекции в `read/`.
Кросс-агрегатный запрос не принадлежит ни одному агрегату, поэтому проекции
группируются **по экрану/разделу фронта**, а не по агрегату.

Шаблон — `read/clients/ClientListView.kt` + `DbClientListView.kt`:

| Элемент | Правило |
|---|---|
| Интерфейс `XxxView` | один метод, `context(ctx: EmployeeRequestContext, tr: Transaction)` |
| Реализация `DbXxxView` | один SQL на запрос (+ отдельный `COUNT` для пагинации) |
| Вход `XxxQuery` | собственный тип; нормализация (`limit.coerceIn`, `blank → null`, маппинг полей сортировки) — работа routes |
| Выход | **тип из `api.schemas` напрямую** |
| Тест | прямой DB-тест в `server/src/test/kotlin/org/athletica/crm/read/` |

Ограничения слоя:
- `read/` **не импортирует** `domain/**` — ни агрегаты, ни репозитории. Только SQL по таблицам.
- Фильтрация, сортировка, пагинация и подстановка имён — **в SQL**.
  Загрузка полного списка (`employees.list()`) ради `associateBy { it.id }` — ошибка.
- Скоуп по `ctx.orgId` (и `branch_id`, где колонка есть) — обязательная часть каждого запроса.
- Правила видимости на чтение (например `CAN_VIEW_ALL_TASKS`) живут в проекции, а не в репозитории агрегата.
- Проекции кабинета клиента `read/clientapp/*` принимают `ClientProfileContext` (данные клиента) или
  `ClientAccountContext` (приглашения и список профилей аккаунта), а не `EmployeeRequestContext`; данные
  клиента проверяют подключённый доступ в том же SQL (`ClientProfileContexts.CONNECTED_ACCESS_IDS`);
  см. «Клиентский контур» в `docs/ARCHITECTURE_CORE.md`.
- Исключение из «сортировки в SQL»: признак, выведенный общим правилом из `core` (например
  `ActiveStatus` — «заканчивается», «к закрытию»), считается в Kotlin, а не копируется в SQL;
  сортировать по нему в Kotlin допустимо только в непостраничной проекции с небольшим ответом
  (состав одной группы — `DbGroupRosterView`). «Сегодня» такая проекция получает из `XxxQuery`
  (момент `now` из routes), а не из `now()` базы — иначе сценарии по дате не тестируются.

Собственный row-тип вместо схемы заводится только при одном из трёх условий:
1. проекция кормит больше одного представления (список + CSV-экспорт);
2. ответ нельзя собрать одним SQL — например, ссылки на вложения подписывает
   объектное хранилище (`TaskDetailRow` → `TaskDetailResponse` в routes);
3. часть полей зависит от прав или локали.

Материализованных (событийных) проекций нет и не планируется: чтение идёт
синхронным SQL по таблицам записи. Интерфейс `XxxView` — точка, в которой такой
переход был бы возможен без изменения routes.

### 2. Ошибки — исключения
```kotlin
context(ctx: EmployeeRequestContext, tr: Transaction)
suspend fun rename(id: GroupId, name: NonBlankName): Group {
    val group = ensureNotNull(groups.byId(id)) { CommonDomainError("GROUP_NOT_FOUND", "Группа не найдена") }
    ensure(ctx.hasPermission(CAN_MANAGE_GROUPS)) { CommonDomainError("PERMISSION_DENIED", "Нет прав") }
    return group.renamed(name)
}
```

- Иерархия (`core/errors/AppError.kt`): `AppError` — `open class` поверх `RuntimeException`
  с `code` и `message`; `DomainError : AppError` — бизнес-ошибка; `CommonDomainError` — data class на 80% случаев.
- Ожидаемая ошибка бросается `throw` или через `ensure`/`ensureNotNull` из `core/errors` (Kotlin contracts:
  после вызова работает smart cast). `require`/`check` не подходят — у них нет `code`.
- HTTP-ответ на ошибку даёт только `StatusPages` в `Application.kt`: `EmployeeBlocked`/`SessionRevoked` → 401,
  `DomainError` и `InvalidValue` → 400 `ErrorResponse(code, message)`, всё остальное → 500 `INTERNAL_ERROR` с записью в лог.
  Маршрут ошибки не ловит.
- `catch` — только по конкретному типу и только на границах: `StatusPages`; верхний цикл фоновых задач и CLI
  (`Exception`); вызов инструмента в `AssistantService` (`DomainError` → JSON для модели); сериализаторы умных
  конструкторов (`DomainError` → `SerializationException`); `ValueParsers` и разбор строк импорта (ошибка строки);
  `VerificationCodeDelivery` (`CodeDeliveryError.Undeliverable` → следующий канал); вебхук ЮKassa
  (`PaymentAlreadyProcessed` → 200). Обёртки библиотек на границе
  ловят исключения библиотеки. Широкий `catch` в бизнес-логике запрещён.
- Транзакция `Database.transaction` откатывается на любом исключении.

### 3. Kotlin Context Parameters (Receiver Types)
```kotlin
// Function requires RequestContext in scope
context(RequestContext)
suspend fun clientList(request: ClientListRequest): List<ClientListItem> {
    // RequestContext is implicitly available (userId, orgId, acting employee)
}

// Caller provides context via context() builder
context(db, requestContext) {
    val result = clientList(request)
}
```

**Why contexts?**
- Eliminates parameter passing through deep call stacks
- Makes permission/audit context explicit at call site
- Type-safe alternative to thread-local storage

### 4. Request Flow
```
HTTP Request
    ↓
Сгенерированный Route.xxxRoutes(): authenticate("EmployeeJwt"), разбор тела и query
    ↓
contextFromRequest() → EmployeeRequestContext (JWT claims + permissions)
    ↓
метод реализации XxxApi с context(ctx: EmployeeRequestContext)
    ↓
UseCase function (context(RequestContext) suspend fun ...)
    ↓
Domain repository (context(RequestContext, tr: Transaction) ...)
    ↓
Database query + audit log
    ↓
HTTP Response (ErrorResponse or data)
```

### 5. Permission Checking
- `EmployeeRequestContext` holds the acting `employee: Employee` and implements `UserActor by employee`
- `Employee` is a `UserActor`: `employee.hasPermission(p)`; role/grant/revoke settings (`EmployeePermission`) are private to the implementation
- Employee identity and branches come from the context: `ctx.employee.id`, `ctx.employee.availableBranches`
- The employee is loaded from the database once per request (caching planned)
- Used in domain layer to restrict operations: `require(ctx.hasPermission(CAN_VIEW_CLIENT_BALANCE))`

### 6. Audit Logging
- Changes logged through `AuditLog` interface (decoupled)
- `PostgresAuditLog` persists to database
- Useful for compliance and user action tracking
- Example: `audit.log(AuditEvent(action = "CLIENT_CREATED", clientId = clientId))`

## Testing

### Test Organization
- **Domain tests** (`domain/*Test.kt`): Test repositories in isolation
- **UseCase tests** (`usecases/*Test.kt`): Test business logic orchestration
- **TestPostgres**: Singleton that manages PostgreSQL TestContainer lifecycle
- Tests truncate database between test methods (`@Before fun setUp()`)

### Test Patterns
```kotlin
@Test
fun `my test`() = runTest {
    // Setup: Insert test data directly via SQL
    val clientId = insertClient(orgId, "Test Client")

    // Act: Call function with test context
    val clients = TestPostgres.db.transaction {
        context(testContext, this) {
            clientList(ClientListRequest())
        }
    }

    assertEquals(1, clients.size)
}

// Ожидаемая ошибка — assertFailsWith с проверкой кода
val error = assertFailsWith<CommonDomainError> { /* вызов */ }
assertEquals("GROUP_NOT_FOUND", error.code)

// Test context: shared helper employeeContext() (server/src/test/.../TestEmployeeContext.kt)
// builds EmployeeRequestContext around an EmployeeStub; no permissions by default
private val testContext = employeeContext(orgId = orgId)

// With permissions / restricted branches
private val managerContext =
    employeeContext(
        orgId = orgId,
        permissions = EmployeePermission(emptyList(), setOf(CAN_MANAGE_TASKS), emptySet()),
        availableBranches = EmployeeBranchAccess.Selected(listOf(branchId)),
    )
```

### Running Tests
```bash
./gradlew test                                    # Run all
./gradlew test --tests "*ClientListTest"         # By class
./gradlew test --tests "*ClientListTest*возвращает*"  # By name pattern
./gradlew compileTestKotlin -v                   # Verify compilation
```

## Key Technical Decisions

### Database Access: R2DBC
- **Why**: Non-blocking reactive database access (compatible with Kotlin coroutines)
- **Pattern**: `Transaction` receiver type for queries; `.bind(name, value)` for prepared statement parameters
- **Pooling**: `r2dbc-pool` for connection pooling

### Multimodule Gradle
- **server**: JVM-only; entity IDs, `Money` и прочие типы `core` — в нём же
- Модели запросов и ответов — сгенерированные из спеки классы `org.athletica.crm.api.generated.models`
  (не редактируются). Логика над ними (`reportChange`, `exportFormat` и т. п.) — функции-расширения в
  `org.athletica.crm.api`, а не в моделях

### Error Handling Strategy
- **Иерархия ошибок** (`core/errors/AppError.kt`): `AppError` — любая ожидаемая ошибка (исключение);
  `DomainError : AppError` — бизнес-ошибка, `StatusPages` отвечает HTTP 400 с её `code`/`message`;
  любая другая `AppError` (например, ошибка инфраструктуры) — HTTP 500 `INTERNAL_ERROR`. См. «Ошибки — исключения»
- **Common errors**: `CommonDomainError(code: String, message: String)` for 80% of cases
- **Client errors**: HTTP 400 (validation) → 404 (not found) → 409 (conflict)
- **Server errors**: HTTP 500 (log to audit trail)
- Never expose sensitive details in error messages (e.g., no SQL errors)

### Make Illegal States Unrepresentable (Smart Constructor / Parse, Don't Validate)
Если у типа есть инвариант (формат строки, диапазон значения, набор допустимых символов),
он должен проверяться **в момент создания**, а не в каждом callsite.
Этот паттерн известен как **Smart Constructor** (FP-сообщество),
**Parse, Don't Validate** (Alexis King) и **Make Illegal States Unrepresentable** (Yaron Minsky).

Реализация в Kotlin: `value class` с приватным основным конструктором и фабричным методом
в `companion object`, который бросает `DomainError`. Дополнительно — `String.toX()`-расширение
для удобства и кастомный `KSerializer`, чтобы инвариант проверялся уже на десериализации:
сериализатор ловит `DomainError` и бросает `SerializationException`.

**Пример** — `CustomFieldKey` (`server/src/main/kotlin/org/athletica/crm/core/customfields/CustomFieldKey.kt`):
```kotlin
@Serializable(with = CustomFieldKey.Serializer::class)
@JvmInline
value class CustomFieldKey private constructor(val value: String) {
    companion object {
        private val REGEX = Regex("[a-z_]+")
        fun from(value: String): CustomFieldKey {
            if (!value.matches(REGEX)) {
                throw CommonDomainError("INVALID_FIELD_KEY", "...")
            }
            return CustomFieldKey(value)
        }
    }
    object Serializer : KSerializer<CustomFieldKey> {
        override fun deserialize(decoder: Decoder): CustomFieldKey =
            try {
                from(decoder.decodeString())
            } catch (err: DomainError) {
                throw SerializationException(err.message)
            }
        // ...
    }
}
fun String.toFieldKey(): CustomFieldKey = CustomFieldKey.from(this)
```

Когда применять: любые «string-обёртки» с непустым множеством запрещённых значений
(machine keys, slugs, формат идентификатора, ограниченные диапазоны).
Для простых тегов-обёрток без инвариантов (Entity ID на UUID v7) приватный конструктор
не нужен — любой `Uuid` валиден.

### Деньги — только через `Money`

Денежные значения (балансы, суммы операций, цены, корректировки) в коде
представляются исключительно типом `org.athletica.crm.core.money.Money`.
Использование `Double`, `Float`, `BigDecimal` или «голых» `Long`/`Int`
для денежных полей запрещено: `Double`/`Float` теряют точность на сложении,
а `Long`/`BigDecimal` теряют валюту.

`Money` хранит сумму в минорных единицах (`Long`, копейки/центы) и валюту
(`Currency`). Арифметика между разными валютами — программная ошибка
(`IllegalArgumentException`); конвертации валют в продукте нет.
Валюта организации задаётся на регистрации и в дальнейшем readonly.

На границе с БД использовать `Row.asMoney(column, currency)` и
`Money.toDbDecimal()` (см. `storage/Database.kt`); форматирование для UI —
через `Money.formatted`. Валюта операции совпадает с валютой организации
(`RequestContext.currency`).

```kotlin
val amount = Money(120_050, Currency.RUB)  // 1200,50 ₽
amount.formatted                            // "1 200,50 ₽"
amount + Money(5_000, Currency.RUB)         // ок
amount + Money(100, Currency.USD)           // IllegalArgumentException
```

### Ссылки между агрегатами — только по идентификатору

Доменная сущность одного агрегата не должна содержать **объект** другого агрегата —
только его идентификатор (Evans, *DDD*; Vernon, *Implementing DDD*).
Например, в `ClientBalanceEntry` и `OrgBalanceEntry` поле `performedBy` имеет тип
`EmployeeId?`, а не `PerformedBy(id, name)`.

Сборка человекочитаемого представления (имя сотрудника, аватар и т.п.) — задача
**слоя routes / projection**: загрузить нужные агрегаты по id и собрать схему ответа.
Domain ничего не знает про схемы запросов и ответов, сериализацию и UI-нужды.

Признаки нарушения: импорт из `org.athletica.crm.api.schemas.*` внутри `domain/*`,
`@Serializable` на доменной сущности, поля-объекты соседних агрегатов в data class-ах.

### Нарушения ограничений БД
- Нарушение ограничения (unique, FK, check) в `execute`/`list`/`firstOrNull`
  бросается как `ConstraintViolation(constraint)` (`storage/DbError.kt`) — HTTP 500, если не перемаплено.
- Ожидаемое нарушение переводится в доменную ошибку по имени ограничения прямо в запросе:
  `.onViolation("uq_groups_org_name") { CommonDomainError(...) }`. `catch` исключений драйвера в `domain/` не нужен.
- Значение, которое PostgreSQL отверг как данные (SQLSTATE класса 22 из списка в `storage/DbError.kt`: длина строки,
  переполнение числа, неразбираемая дата), бросается как `InvalidValue` — HTTP 400 `INVALID_VALUE`: значение пришло
  от клиента. Прочие ошибки класса 22 (деление на ноль, неизвестный пояс в `AT TIME ZONE`) — ошибка запроса, HTTP 500.
- Прочие ошибки драйвера (соединение, синтаксис SQL) остаются исключениями.

## Dependency Injection (Manual)

Located in `Di.kt`:
- **Database**: Singleton R2DBC connection pool (lifecycle: startup → shutdown)
- **Services**: Instantiated per module (e.g., `DbClients()`)
- **Config**: JwtConfig, PasswordHasher
- Routes registered in `Application.kt` with DI context passed

No reflection-based DI framework; all wiring is explicit and visible.

## Common Development Tasks

### Adding a New Usecase (команда)
1. Create business logic in `usecases/[domain]/` (context-based)
2. Create test in `server/src/test/kotlin/org/athletica/crm/usecases/`
3. Описать операцию в спеке `typespec/main.tsp`, выполнить `mise run generate` и реализовать
   новый метод сгенерированного `XxxApi` в `routes/[Domain]Routes.kt`
4. Return the result; expected failures are thrown as `DomainError`

Если функция ничего не меняет и только собирает данные — это не usecase,
а проекция: см. ниже.

### Adding a New Query (чтение)
1. Создать `read/[раздел]/XxxView.kt`: интерфейс + `XxxQuery`; возвращать тип из `api.schemas`
2. Создать `read/[раздел]/DbXxxView.kt` — один SQL, скоуп по `ctx.orgId`
3. Зарегистрировать в `ReadViews`
4. Описать операцию в спеке, перегенерировать и в методе `XxxApi` (routes) вызвать `views.xxx`;
   нормализацию запроса делать там же
5. Написать DB-тест в `server/src/test/kotlin/org/athletica/crm/read/[раздел]/`

### Adding a New Domain Aggregate
1. Create entity and repository in `domain/[newdomain]/`
2. Use `DbX` class for database implementation
3. Optional: Create `AuditX` class if changes need auditing
4. Write domain tests in `server/src/test/kotlin/org/athletica/crm/domain/`

### Modifying Database Schema
1. Create new Liquibase changelog in `server/src/main/resources/db/changelog/`
2. SQL changes are auto-applied on startup (Liquibase)
3. Tests restart with fresh schema (TestContainers)

### Adding a Permission Check
1. Add permission to `Permission` enum (core/permissions/Permission.kt)
2. Check in domain layer: `require(ctx.hasPermission(CAN_DO_X))`
3. Return `CommonDomainError("PERMISSION_DENIED")` on check failure

## Documentation References
- **Ubiquitous Language**: See README.md for domain terms (Client, Group, Discipline, etc.)
- **Architecture Deep Dive**: See `docs/ARCHITECTURE_CORE.md`
- **Use Cases**: See `docs/USECASES_CORE.md` for all 28+ business flows
- **Finance Ledger**: See `docs/ledger.md` for accounting rules
- **Quick Reference**: See `docs/QUICK_REFERENCE.md` for developer cheat sheet
- **CLI**: See `docs/cli.md` for run modes (`serve`) and admin commands (`admin org ...`)

## Code Style & Conventions

### General Principles
- Prefer `val` over `var`; prefer immutable data structures
- Pass dependencies via constructor; no global state
- Prefer pure functions; avoid side effects

### Command Query Separation (CQS) — Method Naming
- **Query** (returns a value, no state change): name as a **noun** describing the result — e.g., `accessToken`, not `makeAccessToken`
- **Command** (performs an action, returns `Unit`): name as a **verb** describing the action — e.g., `sendEmail()`, `user.save()`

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

API проектируется под нужды фронтенда: обработчик запроса собирает готовый ответ из доменных сущностей. Логика отображения не просачивается в доменные модели — они остаются независимыми от фронтенда. Сборка ответов для фронта происходит в обработчике запроса (routes).

### Domain Model Independence from API Schemas

Доменные модели (интерфейсы репозиториев, сервисов, агрегаты) **не должны** импортировать или использовать классы из пакетов `api.schemas`, `request`, `response` и т.п.

Правило защищает инварианты агрегата и **не распространяется** на `read/`:
у проекции инвариантов нет, её единственная задача — отдать то, что нужно экрану,
поэтому она возвращает схемы напрямую (см. «Чтение: слой `read/`»).

```kotlin
// Bad — доменный интерфейс зависит от API-схемы
import org.athletica.crm.api.schemas.settings.DisplaySettings

interface UserDisplaySettings {
    context(ctx: RequestContext, tr: Transaction)
    suspend fun get(): DisplaySettings
}

// Good — доменный интерфейс оперирует собственными типами; маппинг в роуте
interface UserDisplaySettings {
    context(ctx: RequestContext, tr: Transaction)
    suspend fun get(): UserSettings
}

// В роуте:
val settings = userDisplaySettings.get()
call.respond(settings.toDisplaySettings())
```

### Iteration
Use `forEach` instead of `for` for side effects over collections (internal vs external iteration).
`for` is only acceptable when `break`, `continue`, or non-local `return` is needed inside the body.

```kotlin
// Bad
for (clientId in request.clientIds) {
    audit.logUpdate("client", clientId, auditData)
}

// Good
request.clientIds.forEach {
    audit.logUpdate("client", it, auditData)
}
```

### Minimize Variable Span
Declare variables as close as possible to their first use (Code Complete, Ch. 10).

### Curly Braces
Always use `{}` with `if`, `for`, `while`, even for single-expression bodies.

```kotlin
// Bad
if (updatedRows == 0L) raise(UserNotFound(...))

// Good
if (updatedRows == 0L) {
    raise(UserNotFound(...))
}
```

### Comments and Documentation
- No inline comments except `// TODO` and `// FIXME`
- All documentation and comments must be in **Russian**
- Every class and every function must have KDoc explaining its purpose
- Document fields individually before each field, not in the class-level KDoc
- Follow [Kotlin documentation comments conventions](https://kotlinlang.org/docs/coding-conventions.html#documentation-comments): avoid `@param`/`@return` tags — describe parameters inline using `[paramName]` references; tags are only acceptable when the description is too long to fit in the main text
- No commented-out or dead code

### Dependency Injection
Inject via constructor only. Field injection and `lateinit var` are forbidden except when no other initialization is possible. Prefer `val`; use `by lazy` when the dependency requires a resource that starts after class construction.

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
  как в Kotlin-коде.

Типовые приёмы с примерами — в `crm/web/README.md`.

## Known Constraints & Gotchas

1. **Context Parameters Are Lexically Scoped**: If you `context(ctx)` and then call a function that also expects `context(RequestContext)`, the inner function must be called *within* the outer context block. No implicit shadowing.

2. **TestPostgres.truncate() Is Global**: All tests share the same database connection pool. Use `@Before` to clean up between tests, or tests will pollute each other.

3. **Broad `catch` Swallows Domain Errors**: `catch (e: Exception)` also catches `DomainError`. Catch only concrete types, and only at the boundaries listed in «Ошибки — исключения».

4. **FK Constraints on Insert**: If you insert a client with a non-existent orgId, PostgreSQL will reject it. Tests use valid IDs; production must validate.

5. **Audit Logging is Not Transactional**: If a transaction commits but audit fails, the action is recorded without the audit log. Design audit as best-effort.

6. **Permission Checks Are Point-in-Time**: Permissions are loaded once at request start. If permissions change mid-request, the request doesn't see the change. For long-running operations, consider re-checking.

## Future Improvements (Planned)
- Permission caching with TTL (see `EmployeePermissions.kt`)
- GraphQL API (alternative to REST)
- Real-time notifications via WebSockets
- Payment integration
