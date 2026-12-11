# server — сервер API на Rust

Сервер API CRM и кабинета клиента. Перенесён с Kotlin/Ktor раздел за разделом; решения и порядок работ —
`openspec/changes/rust-server-migration/` (`design.md`, `tasks.md`). Kotlin-сервер удалён (задача 14.5), сравнения
с ним ниже — история переноса; его код — в истории git до задачи 14.5.

## Крейты

Cargo workspace из шести крейтов по слоям (design.md, D2). Граф зависимостей держит правила слоёв:
`read` не видит `domain`, `domain` не видит `api`.

| Крейт (пакет) | Содержит | Зависит от |
|---|---|---|
| `crates/core` (`athletica-core`) | ID-типы, `Money`, умные конструкторы, `AppError`, `Clock`, `Lang`, контексты запроса, права | — |
| `crates/i18n` (`i18n`) | тексты ru/en, шаблоны, множественное число, форматирование дат | `core` |
| `crates/api` (`api`) | сгенерированные из спеки модели, трейты `XxxApi`, роутеры (руками не правится) | `core` |
| `crates/domain` (`domain`) | агрегаты, репозитории, `usecases` | `core`, `i18n` |
| `crates/read` (`read`) | проекции; возвращают модели `api` | `core`, `i18n`, `api` |
| `crates/server` (`server`) | реализации `XxxApi`, ручные маршруты, `infra`, `AppState`, воркеры, CLI, демо, `main` | все |

Пакет ядра называется `athletica-core` (в коде — `athletica_core`): имя `core` занято встроенной библиотекой Rust.

`core` (ID, `Money`, умные конструкторы, `AppError`, `Clock`, `Lang`, права, контексты запроса `auth.rs`,
фикстура тестов `testing.rs`), каркас `i18n` и в `server` — HTTP-слой ошибок, `Accept-Language`, конфигурация,
`AppState`, аутентификация (`auth/`), тестовый хук часов и `athletica serve` — группа 3; код `api` — эмиттер
`axum` (группа 2, см. «Сгенерированный код»); `domain`, `read` и реализации `XxxApi` наполняются по разделам
(«Перевод раздела»). Проверить граф:

```bash
cargo tree --depth 1 -p read    # нет domain
cargo tree --depth 1 -p domain  # нет api
```

## Инструменты

Rust и `cargo-nextest` ставит mise из `mise.toml` (версия Rust совпадает с `rust-toolchain.toml`):

```bash
mise install
```

## Команды

Из корня репозитория:

```bash
mise run check        # cargo fmt --check, clippy -D warnings, cargo nextest run, check-clock
mise run check-clock  # бизнес-время только через Clock
```

Из `server/`:

```bash
cargo build
cargo nextest run                     # все тесты
cargo nextest run -p domain           # тесты одного крейта
cargo fmt --all                       # форматирование
```

Правила кода (design.md, D16): clippy с `-D warnings` и `unwrap_used`/`expect_used` (в тестах разрешены,
`clippy.toml`), `missing_docs` — документация на русском у публичных элементов (`[workspace.lints]` в `Cargo.toml`).

`check-clock` (design.md, D8) запрещает `Timestamp::now()`, `Zoned::now()`, `SystemTime::now()` вне
`server/src/main.rs`, реализаций часов `core/src/clock*`, каталогов `security/`, `auth/`, `clientapp/codes/`
и `assistant/provider/`, а также `now()`/`CURRENT_DATE`/`CURRENT_TIMESTAMP` (ключевые слова SQL — заглавными) в `domain` и `read`, кроме
файлов очередей `domain/src/events/outbox.rs`, `domain/src/mail/outbox.rs`, `domain/src/business_processes/runs.rs`
и служебной отметки `channel_bindings.last_inbound_at`.

## Сгенерированный код

`crates/api/src/generated/` пишет эмиттер `typespec/emitters/axum` по спеке `typespec/main.tsp` и привязкам
`typespec/bindings/rust.tsp` (`mise run generate`, см. `typespec/README.md`); каталог коммитится, CI-job
`contracts` сверяет его с перегенерацией. Руками не правится. Рядом — рукописный `crates/api/src/support.rs`:
`Call` (запрос и заголовки ответа — аналог `RoutingCall`), разбор тела, query, path и заголовков, ответы.

- `models.rs` — модели serde: необязательное поле — `Option` с `#[serde(default)]`, поле с дефолтом — значение
  по умолчанию, обязательное `T | null` — `Option` без дефолта (пропуск — 400, как в kotlinx); в ответ пишутся
  все поля, `None` — явным `null`, как `serverJson` (`encodeDefaults`); неизвестные поля запроса игнорируются;
  `@discriminated` union — `enum` с `#[serde(tag = …)]`, `Record<T>` — `IndexMap` (порядок ключей Kotlin).
- `<группа>.rs` на каждый `interface` спеки — `pub trait XxxApi` (метод получает `&mut Call`, контекст схемы
  аутентификации — `EmployeeCtx` или `ClientAccountCtx` — и параметры операции) и
  `xxx_routes(api: Arc<S>, auth: Arc<R: AuthResolver>) -> Router`: контекст строится до разбора запроса
  (401 раньше 400), отказ разбора — 400 `INVALID_REQUEST`, `void` — 200 и `{}`, multipart — `Multipart`
  реализации, файл — `Vec<u8>` (`Content-Type` из спеки или, если типов несколько, от реализации).

Модуль `generated` подключён с `#[rustfmt::skip]` и `#[allow(missing_docs, …)]` (`crates/api/src/lib.rs`):
документация — doc-комментарии спеки, а у большинства схем их нет; имена (`…Schema` у вариантов, число
параметров операции) задаёт спека, а не код. Формат вывода — эмиттера, не rustfmt.

Даты, время и ID в JSON и параметрах разбираются строго, как Kotlin: `athletica_core::time::{LocalDate,
LocalTime, Instant}` и ID-типы `core` (`ids::parse_uuid`). Паритет проверяет `crates/api/tests/kotlin_json.rs`
на ответах Kotlin `serverJson` (`tests/fixtures/kotlin_json.json`, см. «Эталоны Kotlin»).
Тело читается через `serde_json::Value` (`support::json`): у повторённого ключа — последнее значение, порядок
ключей `unknown`-полей сохраняется (`preserve_order`), как у kotlinx. Сознательные отличия на негодном вводе
(Rust — 400, Kotlin принимает): kotlinx читает числа и булевы шире JSON — в кавычках (`"minorUnits":"100"`,
`"true"`), булевы без учёта регистра (`TRUE`), целые с экспонентой (`1e2`), дробные через `String.toDouble()`;
часть этого serde_json не пропускает уже как синтаксис, паритет потребовал бы своего лексера. Год из пяти цифр
(`+10000-01-01`) вне диапазона jiff. Клиенты из спеки так не пишут.

## Перевод раздела

Раздел 1 «Справочники» (Branches, Halls, Disciplines, SportCatalog, LeadSources, AttendanceLabels, CustomFields) —
образец для следующих разделов. Kotlin-поведение переносится 1:1: тот же SQL, скоуп по организации (и филиалу,
где он есть в Kotlin), коды ошибок, тексты, записи аудита; права проверяются там же, где в Kotlin (у раздела 1
их нет). Шаблоны:

- **Агрегат** — [`crates/domain/src/branches.rs`](crates/domain/src/branches.rs): структура с приватными полями
  и `FromRow`; конструктор `new` и копии-изменения (`renamed`) без записи; команды `save`/`delete` —
  `async fn(&self, ctx: &EmployeeCtx, tx: &mut PgConnection)`; репозиторий — свободные функции модуля
  (`by_id`, `by_ids`), без трейта. Ожидаемое нарушение ограничения — `.on_violation("имя", || AppError::domain(…))`,
  тексты — из `i18n` на `ctx.lang`. Аудит пишет сам агрегат в той же транзакции —
  [`crates/domain/src/audit.rs`](crates/domain/src/audit.rs) (в Kotlin — декораторы `AuditXxx`), снимок — `json!`
  с теми же ключами, что `@Serializable`-класс Kotlin. Бизнес-время агрегат получает аргументом
  (`save(…, now: Timestamp)` в [`attendance_labels.rs`](crates/domain/src/attendance_labels.rs)), а не часами.
  Умный конструктор домена с локализованной ошибкой — `LeadSourceDescription::parse(raw, lang)` в
  [`lead_sources.rs`](crates/domain/src/lead_sources.rs); формат JSON-колонок — в `core`
  (`CustomFieldDefinition::config`, `compact_json` — запись Kotlin `appJson` без значений по умолчанию), набор
  целиком с аудитом разницы — [`custom_fields.rs`](crates/domain/src/custom_fields.rs).
- **Проекция** — [`crates/read/src/refdata.rs`](crates/read/src/refdata.rs): функция
  `async fn(ctx, conn: &mut PgConnection, …) -> Result<Модель api, AppError>`, один SQL со скоупом по
  `ctx.org_id`, строки — кортежи `query_as`, собранные в модель `api`; правило видимости — в том же SQL
  (`branches`: доступные сотруднику филиалы). Данные без БД — тоже проекция
  ([`sport_catalog.rs`](crates/read/src/sport_catalog.rs)).
- **Реализация `XxxApi`** — [`crates/server/src/refdata.rs`](crates/server/src/refdata.rs): трейты раздела
  реализованы на [`AppState`](crates/server/src/state.rs) (как `xxxApi(di.…)` в Kotlin). Команда:
  разбор ввода (`LeadSourceDescription::parse`) → `self.db.begin()` → агрегат → `tx.commit()`; ошибка `?`
  откатывает транзакцию на drop. Чтение: `self.db.acquire()` → проекция. Время — `self.clock.now()`.
  `routes(&state)` раздела подключается в `app()` ([`lib.rs`](crates/server/src/lib.rs)); тест модуля
  перечисляет все операции раздела по спеке и проверяет, что каждая смонтирована (401 без токена, а не 404).
- **DB-тест** — `#[cfg(test)] mod tests` рядом с кодом (один тестовый бинарник на крейт),
  `#[tokio::test]`, `TestDb::new()` и `db.ctx()` (организация и пользователь в базе, контекст сотрудника —
  [`core/src/testing.rs`](crates/core/src/testing.rs)); пример — тесты в `branches.rs` и `read/src/refdata.rs`.
  После ожидаемой ошибки SQL транзакция прервана — дальше новая `db.pool.begin()`; аудит проверяется
  запросом к `audit_logs`. Порт Kotlin-тестов — по смыслу, не построчно.
- **Тексты** — модуль раздела в `i18n` ([`crates/i18n/src/refdata.rs`](crates/i18n/src/refdata.rs)), константа
  `Text` на ключ `Messages`, шаблон — функция с `match lang`.
- **nginx** — одна regex-`location` раздела со списком префиксов в `deploy/nginx/prod.conf.template` и
  `dev/nginx/dev.conf` (порядок — `deploy/DEPLOY.md`, раздел 9).

Доменных событий раздел 1 не ставит; тест формата `payload`/`event_type` (design.md, D12) появляется с первым
разделом, который их ставит.

Раздел 2 «Организация и сотрудники» (Org, Employees, Roles, Profile, UserDisplaySettings, Audit) — по тем же
шаблонам; HTTP-слой — [`crates/server/src/org.rs`](crates/server/src/org.rs). Особенности:

- **Права.** Владелец организации имеет все права (`EmployeeActor::has_permission`, как `DbEmployee.hasPermission`);
  команды над сотрудниками и ролями — только владельцу (`domain::employees::require_manage_employees`).
- **Время.** Найм, блокировка, присутствие в списке сотрудников — бизнес-часы (`self.clock.now()`); окно списка
  сеансов (refresh TTL 30 дней) и сроки письма подтверждения email — системное время, как у Kotlin
  (`JwtConfig.now()`, `Clock.System` в `EmailVerifications`): `system_now()` в `crates/server/src/auth/`.
- **Пароли.** Хеши — `domain::passwords` (их пишут смена пароля и выдача доступа); `server::auth::password` —
  реэкспорт.
- **Outbox.** Доменных событий раздел не ставит; пишет очередь писем `org_emails` (доступ сотрудника,
  повторное подтверждение email; адрес ссылки — `CRM_PUBLIC_URL`). Формат писем, ссылка подтверждения, снимок
  аудита изменения сотрудника и проверка хешей Rust в `PasswordHasher` сверяются с фикстурой, выданной Kotlin, —
  `crates/server/tests/fixtures/kotlin_section2.json` (тест `crates/server/tests/org.rs`; хеши Rust,
  которые проверял Kotlin, — `rust_password_hashes.json`).
- **Настройки отображения** Rust хранит полным JSON модели, Kotlin — без значений по умолчанию; оба читают оба
  варианта (поля модели с умолчаниями).
- **Аватары и логотип.** Ответы раздела несут только `avatarId`: подписывать ссылки через `FileStorage` не нужно.
- **nginx.** Кроме regex-`location` раздела (с `upload` — раздел 6.1), пути `ProfileApi` под общим `/api/auth` —
  точные `location =`; остальной `/api/auth` с лимитами частоты остаётся на Kotlin.

Раздел 3 «Клиенты» (Clients, ClientNotes, медсправки, ClientImport) — HTTP-слой
[`crates/server/src/clients.rs`](crates/server/src/clients.rs), домен `domain::{clients, client_contacts,
client_notes, enrollments, medical_certificates}`, чтение `read::clients`. Особенности:

- **Событий нет.** Раздел пишет только журнал действий (`audit_logs`); задача на подтверждение справки
  завершается прямым `UPDATE tasks`, как `Tasks.completeBySystem`. Тест формата событий (D12) не нужен.
- **«Сегодня» организации** для признаков абонементов и справок — `domain::org::today`: момент `Clock` в поясе
  организации (`AT TIME ZONE` в SQL), как `OrgCalendar.today()`.
- **Список клиентов** — один SQL с фиксированным набором параметров (`PgArguments`): незаданный фильтр
  передаётся `NULL`, условие на него выключается в самом SQL. Признаки абонементов (`ActiveStatus`) считаются
  в Rust (`athletica_core::subscription`), как в Kotlin.
- **Выгрузка** — [`crates/server/src/export.rs`](crates/server/src/export.rs) (аналог `TableExport.kt`): CSV
  пишется вручную по правилам `CSVFormat.DEFAULT` commons-csv (BOM, CRLF, кавычки `QuoteMode.MINIMAL`, защита
  от формул); Excel — `rust_xlsxwriter` (не побайтно как fastexcel: другие метаданные книги, тот же лист,
  форматы и ширины колонок).
- **Ссылки на файлы справки** в карточке подписывает `FileStorage`; загрузку справки из кабинета
  (`MedicalCertificateUploads.kt`) переводит раздел кабинета.
- **Импорт** — [`crates/server/src/client_import.rs`](crates/server/src/client_import.rs) (маппинг, коммит),
  разбор CSV и превью — `read::client_import`, разбор ячеек — `domain::client_import` (аналог `ValueParsers`),
  корректировка баланса строки — `domain::client_payments::adjust` (главная книга, раздел 5). Файл читается из
  хранилища (`FileStorage::get_object`). Тексты ошибок маппинга и строк — русские при любом языке, как в Kotlin.
  Отличия от Kotlin:
  - CSV разбирает свой лексер по правилам commons-csv 1.14, а не крейт `csv`: тот молча принимает незакрытую
    кавычку и символы после закрывающей, Kotlin отвечает на них `CSV_PARSE_FAILED`. Импорт клиентов принимает только
    CSV, как в Kotlin; XLSX (`calamine`) читает только импорт ассистента (задача 12.2).
  - Источник `use_existing` сверяется со списком источников организации: чужой или несуществующий — ошибка
    строки «Источник не найден». В Kotlin внешний ключ пропускает источник другой организации.
  - Строка пишется в своей точке сохранения: доменная ошибка после записи клиента (`FINANCE_AMOUNT_TOO_LARGE`
    корректировки) откатывает и клиента. В Kotlin клиент остаётся при статусе строки `ERROR`, а ошибка SQL в строке
    прерывает транзакцию, и следующая строка падает с 500.
  - Шаблон даты (`dateFormat`) — подмножество `DateTimeFormatter`: поля `d`, `dd`, `M`, `MM`, `y…`/`u…`, литералы
    и текст в кавычках, строгий разбор с резервированием ширины соседних полей, как у Java. Названия месяцев
    (`MMM`), необязательные секции `[…]` и прочие буквы дают «не удалось распознать дату», Kotlin их разбирает.
  - Число кастомного поля — конечное десятичное: `NaN`, `Infinity`, суффиксы `d`/`f` и шестнадцатеричная запись,
    которые принимает `toDoubleOrNull`, — ошибка строки (в Kotlin `NaN` ломал запись JSON).
  - Дата в комментарии корректировки («Импорт CSV … от …», UTC) — по `Clock`, а не по системным часам.
- **nginx.** Раздел переключён на Rust (задача 7.3) одной regex-`location` `^/api/clients/`: под префиксом нет
  путей других разделов, импорт (`import/{parse,commit}`) переведён вместе с разделом.

Раздел 4 «Группы и расписание», часть a «Группы» (задача 8.1) — HTTP-слой
[`crates/server/src/groups.rs`](crates/server/src/groups.rs) (все маршруты `GroupsApi`), домен `domain::groups`
(агрегат, установка расписания `set_schedule_from`, usecase `set_schedule`), чтение `read::groups` (список, выбор,
карточка, состав, занятия группы). Особенности:

- **Сверка занятий.** Смена расписания и тренеров группы сверяет занятия — `domain::schedule_sync` (аналог
  `DbScheduleSync`, предикат `UntouchedSessions` — `untouched`). Это всё, что часть a взяла из домена занятий;
  `Sessions`, `Schedule`, `Home` (8.1b) переиспользуют `schedule_sync` и проверку периода
  `server::groups::check_schedule_period`, общий SQL строки занятия (`SessionSql`) — `read::session_sql`.
- **Событий нет.** Kotlin не ставит доменных событий для групп. Смена расписания пишет уведомление сотрудникам
  (`domain::notifications`): `notifications.content` в форме kotlinx `NotificationContent` с `kind`, читает его пока
  Kotlin (`NotificationsApi`); формат проверяют тесты `notifications` и `set_schedule_notifies_…`.
- **«Сегодня» и «сейчас».** Список, карточка, расписание и сверка — `domain::org::today` по `Clock`; состав
  группы — дата момента `Clock` в поясе организации, занятия группы («последнее/ближайшее») — момент `Clock`.
  Признаки абонементов состава (`ActiveStatus`) и причина внимания с порядком по ней — в Rust, как в Kotlin.
- Отличия от Kotlin — исправления его ошибок; фронт их не замечает: `crm/web` меняет группу только из её
  карточки, которая видна лишь в филиале группы, а тренеров выбирает из сотрудников организации.
  - Группа ищется в организации **и текущем филиале** (`domain::groups::by_id`, проверка группы в
    `set_schedule_from`). В Kotlin `DbGroups.byId` видит группы всех филиалов организации: `set-disciplines` и
    `set-employees` меняют группу филиала, к которому у сотрудника может не быть доступа; `edit` и
    `set-schedule` там тоже пишут, но откатываются на `GROUP_NOT_FOUND` карточки, так что их ответ не меняется.
  - Тренер не из организации — `EMPLOYEE_NOT_FOUND`, как и тренер без доступа к филиалу группы. Kotlin загружает
    тренеров `employees.byIds` (по организации) и молча отбрасывает чужих, отвечая успехом.

Раздел 4, часть b «Занятия, расписание, главная» (задача 8.1) — HTTP-слой
[`crates/server/src/sessions.rs`](crates/server/src/sessions.rs) (все маршруты `SessionsApi`, `ScheduleApi`,
`HomeApi`), домен `domain::sessions` (разовое занятие `create`, отмена, перенос, тренеры занятия; аналог
`DbSessions`, `DbScheduledSession`, декораторов аудита и usecases `createSession`/`rescheduleSession`), outbox
`domain::events`, чтение `read::sessions` (карточка), `read::schedule` (сетка и ключ палитры `color_key_for`),
`read::home` (занятия сегодня, незакрытые журналы); SQL строки занятия — `read::session_sql` (`SessionSql`).
Особенности:

- **Граница с частью c.** Проведение занятия (`complete`, `POST /api/sessions/complete`), журнал, отметки и
  предпросмотр списаний (`DbSessionDebitPreviewView`) — `AttendanceApi`, часть c: агрегат `Session` её ждёт
  (`status`, условие `status = 'scheduled'` в переходах). Планировщик «Закрыть журнал» (`OverdueJournalScheduler`,
  `DueSession`) — воркер, остаётся в Kotlin (D12). Под `/api/sessions/` живут маршруты обеих частей: nginx
  переключает раздел целиком (8.3).
- **События.** Отмена ставит `SessionCancelled` в `domain_events` (`domain::events::publish`, аналог
  `DomainEventBus.publish`): `event_type` — имя класса, `payload` — запись kotlinx с `type`; читает его
  обработчик Kotlin. Формат проверяют `events::tests` и `sessions::tests::cancel_…` (D12). `SessionCompleted`
  ставит проведение — часть c (ниже).
- **«Сегодня» и «сейчас».** Занятия сегодня — дата `domain::org::today` по `Clock`; незакрытые журналы и момент
  отмены (`cancelled_at`) — `self.clock.now()`; окончание занятия переводится в момент в поясе организации в SQL.
- **Филиал.** Занятие видно через группу: все запросы раздела — по организации и филиалу группы занятия.
- Отличия от Kotlin — исправления его ошибок (как в части a). Расписание, карточка группы и виджеты главной
  открывают занятия текущего филиала, но история посещений клиента (`DbClientAttendanceView`, все филиалы) и
  журнал действий ведут и на занятия других филиалов: их карточка в Rust — `SESSION_NOT_FOUND`. Так решено:
  карточка и журнал занятия (8.1c) — текущего филиала, как карточка группы; занятие другого филиала открывается
  после переключения филиала.
  - Занятие ищется в организации **и текущем филиале** (`domain::sessions::by_id`, `read::sessions`), разовое
    занятие создаётся только в группе текущего филиала: занятие группы другого филиала — `SESSION_NOT_FOUND`,
    группа другого филиала при создании — `GROUP_NOT_FOUND`. В Kotlin `DbSessions.byId`, карточка и
    `sessions.new` видят все филиалы организации: отмена, перенос и замена тренеров меняли занятие филиала, к
    которому у сотрудника может не быть доступа.
  - Занятия сегодня на главной — только текущего филиала, как незакрытые журналы рядом; `DbTodayScheduleView`
    показывал занятия всех филиалов (недосмотр выделения слоя `read`, 28fc41b2: спека `schedule` и
    `attendance-control` — текущий филиал, `crm/web` ключует запрос виджета филиалом и ведёт строку на карточку,
    которая в Rust для другого филиала не откроется).
  - Занятие без группы (`group_id` обнуляется удалением группы, которого в продукте нет) — `SESSION_NOT_FOUND`, а
    не `GROUP_NOT_FOUND` карточки.
  - При нескольких ошибках сразу код может отличаться: Kotlin загружает тренеров (`employees.byIds`, сотрудник не
    из организации — `EMPLOYEE_NOT_FOUND`) до проверок времени, группы и состояния занятия, Rust проверяет
    организацию вместе с доступом к филиалу — после них, в порядке `DbSessions.new`/`setEmployees`.

Раздел 4, часть c «Посещаемость» (задача 8.1) — HTTP-слой
[`crates/server/src/attendance.rs`](crates/server/src/attendance.rs) (все маршруты `AttendanceApi`: журнал, отметки,
разовые участники, проведение `POST /api/sessions/complete`, предпросмотр списаний, сводки клиента и группы), домен
`domain::attendance` (отметка `AttendanceMark`, журнал и состав занятия; аналог `DbSessionJournal(s)`,
`SessionRoster`) и `Session::complete` в `domain::sessions`, чтение `read::attendance` (аналог `DbSessionJournalView`,
`DbClientAttendanceView`, `DbGroupAttendanceView`, `DbSessionDebitPreviewView`). Справочник меток и настройки контроля
посещаемости (`domain/attendancecontrol`) переведены раньше (`AttendanceLabelsApi`, `OrgApi`). Особенности:

- **Граница со списаниями.** Списания абонементов (раздел 5) Rust не делает: их сверяет обработчик Kotlin
  `DebitReconciliation` по событиям `SessionCompleted`, `AttendanceMarked`, `AttendanceChanged` (`Di.kt`), которые
  Rust ставит в `domain_events` в транзакции команды, как `DomainEventBus.publish`. Воркер блокирует отметку
  (`Participations.lock`) и читает журнал по текущему состоянию таблиц, поэтому ему всё равно, какой сервер её
  записал. Предпросмотр списаний только читает `memberships`/`membership_debits`; правило подбора абонемента —
  `athletica_core::subscription::candidate_condition`/`candidate_order`, общее с доменным `debit_candidate`
  (часть b раздела 5); в Kotlin оно остаётся в `MembershipCandidateSql` до переключения. Планировщик «Закрыть журнал» (`OverdueJournalScheduler`) остаётся в Kotlin (D12).
- **События.** Payload — запись kotlinx с `type` (`domain::events`). Формат проверяют эталоны
  [`crates/domain/testdata/events`](crates/domain/testdata/events): Rust — `events::tests` (запись совпадает с
  эталоном), Kotlin — `RustEventPayloadsTest` (`DomainEventBus` доставляет эталон обработчику, и запись Kotlin того же
  события совпадает с ним); содержимое событий команд — DB-тесты `attendance::tests`.
- **«Сейчас».** Момент отметки (`marked_at`), проведения (`completed_at`), признак «началось» и «сегодня»
  предпросмотра — `self.clock.now()`; начало занятия переводится в момент в поясе организации в SQL.
- **Права.** Как в Kotlin, отдельных прав у посещаемости нет: достаточно токена сотрудника и доступа к филиалу.
- Отличия от Kotlin:
  - Журнал, отметки, состав, проведение и предпросмотр списаний — занятие **текущего филиала** (решение по ревью
    8.1b, как карточка занятия): занятие другого филиала — `SESSION_NOT_FOUND`. Сводка группы — группа текущего
    филиала, иначе пустая сводка, как для неизвестной группы. Kotlin видит занятия и группы всех филиалов
    организации. История посещений клиента осталась по всей организации, как в Kotlin; её ссылки на занятия других
    филиалов не открываются — это принято.
  - Команды журнала загружают его с блокировкой строки занятия (`FOR NO KEY UPDATE`), а проведение читает состав
    после перехода в `completed`: параллельные отметка, добавление разового участника и проведение идут по очереди.
    Не `FOR UPDATE`: она конфликтует с проверкой FK (`FOR KEY SHARE`) и дала бы дедлок с воркером списаний Kotlin,
    который держит строку отметки (`Participations.lock`) и вставляет `membership_debits` со ссылкой на занятие. В
    Kotlin разовый участник, добавленный между проверкой состава и закрытием, оставался неотмеченным в проведённом
    занятии, а `SessionCompleted` нёс устаревший состав.
  - Занятие без группы (`group_id` обнуляется удалением группы, которого в продукте нет) — `SESSION_NOT_FOUND`; в
    Kotlin команды журнала падали с 500 на `asUuid("group_id")`.

Раздел 4, часть d «Виджеты расписания» (задача 8.2) — HTTP-слой
[`crates/server/src/widgets.rs`](crates/server/src/widgets.rs) (все маршруты `ScheduleWidgetsApi` и
`PublicScheduleApi`), домен `domain::widgets` (агрегат `ScheduleWidget` со своими настройками `WidgetSettings`,
ключ `new_key`; аналог `DbScheduleWidget(s)`, `AuditScheduleWidgets`, `WidgetKeys`), чтение `read::widgets` (аналог
`DbWidgetListView`, `DbPublicScheduleView`). Особенности:

- **Права.** Команды и раздел настроек — право `CAN_MANAGE_WIDGETS` (`requireManageWidgets`), проверка в агрегате
  и в проекции, как в Kotlin: правка, перевыпуск ключа и удаление чужого или несуществующего виджета —
  `WIDGET_NOT_FOUND` раньше `PERMISSION_DENIED`, создание — сразу `PERMISSION_DENIED`.
- **Публичное расписание** — без токена сотрудника: организация и филиал — по ключу, язык ошибки — по
  `Accept-Language`. Неизвестный, выключенный, удалённый и перевыпущенный ключ — одна ошибка 400
  `WIDGET_UNAVAILABLE`. Успешный ответ несёт `Cache-Control: public, max-age=60`, ошибка — без него; CORS-заголовков
  нет, как в Kotlin (страница `/widget/<ключ>` и API — один хост). Выключенные в виджете поля отсекает `CASE` в
  SQL; в ответе нет идентификаторов и данных клиентов.
- **«Сегодня».** Период показа — с понедельника недели «сегодня» до «сегодня» + горизонт; «сегодня» — момент
  `self.clock.now()` в поясе организации (`AT TIME ZONE` в SQL).
- **Ключ** — 32 байта генератора ОС (`OsRng`) в base64url без выравнивания, 43 символа, как `newWidgetKey`
  (`SecureRandom`); в журнал аудита не пишется.
- Отличий от Kotlin нет: SQL, коды и порядок ошибок, снимки аудита (`ScheduleWidgetAuditData`,
  `{"keyRegenerated": true}`) перенесены 1:1. Сохранено и поведение `create` с идентификатором уже существующего
  виджета своего филиала: upsert перезаписывает настройки (ключ остаётся) и пишет в журнал создание.
- **nginx.** Раздел 4 (части a–d) переключён на Rust (задача 8.3) одной regex-`location`
  `^/api/(groups|sessions|schedule|home|attendance|schedule-widgets|public/schedule-widget)(/|$)`: все 34 пути спеки
  под этими префиксами есть в роутере, путей других разделов под ними нет (`attendance-labels` — раздел 1, отдельный
  префикс). Публичное расписание переключено точным путём, чтобы будущие `/api/public/*` других разделов не ушли на
  Rust; раньше оно шло общей `location /api/` без лимитов частоты и своих заголовков, так что переносить нечего,
  `Cache-Control` ставит Rust. Страница `/widget/` остаётся у фронтенда. Воркеры раздела (`OverdueJournalScheduler`,
  списания `DebitReconciliation`) работают в процессе Kotlin, а не через HTTP, и переключением не затронуты.

Раздел 5 «Финансы», часть a «Главная книга и тарифы» (задача 9.1) — домен `domain::ledger` (аналог `Ledger`,
`LedgerEntry`, `LedgerEntries`: ленивые счета, блокировка аванса и долга, остаток на дату, запись, сторно; шаблоны
проводок `docs/ledger.md` — `ledger::entries`), корректировка аванса `domain::client_payments::adjust` (из
`ClientPayments` пока только она — её делает импорт клиентов), тарифы — HTTP-слой
[`crates/server/src/tariffs.rs`](crates/server/src/tariffs.rs) (все маршруты `TariffsApi`), агрегат `domain::tariffs`,
список `read::tariffs`. Особенности:

- **Время.** Книга создаётся на момент `Ledger::new(self.clock.now())`, как `Ledger(calendar, clock)`: «сегодня»
  организации (дата сторно, запрет будущей даты, текущий остаток) — `domain::org::today` этого момента, он же —
  `created_at` транзакции. Книга принимает только `EmployeeCtx`: служебный контекст Kotlin (`SystemRequestContext`)
  нужен воркерам, они переезжают в разделе 10.
- **Проверки.** Запись проверяет `LedgerEntry::of` (не меньше двух ненулевых проводок в валюте организации с нулевой
  суммой — сумма считается в `i128`, как `BigInteger`; кассовая — со статьёй, кроме перевода и ввода остатков), аванс
  под блокировкой, дату, контрагента и `advance_used`; коды и текст `ledgerError` — те же. Корректировка сама
  проверяет право, сумму и причину (`FINANCE_AMOUNT_INVALID`, `FINANCE_REASON_REQUIRED`), как `ClientPayments.adjust`.
- **Тарифы** — без проверки прав, как в Kotlin; аудит (`subscription_tariff`, действие `update`, снимок
  `TariffPlanAuditData` или `{"archived": …}`) пишет агрегат. `TARIFF_NOT_FOUND` — по-русски при любом языке, как в
  Kotlin. Список — проекция `read::tariffs` (в Kotlin — `TariffPlans.list` агрегата), тот же SQL.
- Отличий в поведении от Kotlin нет, перенесены 1:1 и его странности: `create` с идентификатором тарифа другой
  организации ничего не меняет (upsert с `WHERE org_id`), но отвечает успехом и пишет аудит; цена тарифа не
  проверяется на валюту и знак. Импорт клиентов больше не читает «сегодня» организации заранее: дату корректировки
  берёт книга.

Раздел 5 «Финансы», часть b «Абонементы» (задача 9.1) — HTTP-слой
[`crates/server/src/memberships.rs`](crates/server/src/memberships.rs) (все маршруты `MembershipsApi`), агрегат
`domain::memberships` (состояния, выдача, активация, закрытие, отзыв, заморозка, продление, списания, сторно,
погашение долга, сверка списания `reconcile_debit`; правила срока и заморозки — `memberships::rules`), проекции
`read::memberships` (история, неоплаченные занятия, оплата продаж абонементов). Особенности:

- **Выдача и продажа.** Выдача оформляет продажу `domain::sales::create` (аналог `Sales.create`: проверки, позиции,
  проводка «продажа») и, если передана оплата, принимает её `domain::client_payments::pay` (аналог
  `ClientPayments.pay`) в той же транзакции. Из кассовых счетов и статей — только проверка активного счёта и
  системная статья (`domain::cash_accounts`, полностью — 9.2). Отмена, возврат, выплаты, `SalesApi` — часть c.
- **Правило подбора** — одно, в `athletica_core::subscription` (`candidate_condition`, `candidate_order`):
  его используют доменный `debit_candidate` и предпросмотр `read::attendance::debit_preview`; сценарии
  `DebitCandidateScenariosTest` гоняются на обоих (`server::candidate_scenarios`).
- **Списания по журналу** делает по-прежнему воркер Kotlin `DebitReconciliation` (раздел 14): Rust-отметки ставят
  события, воркер сверяет. Доменная сверка `reconcile_debit` переведена и покрыта тестами на примерах
  `DebitReconciliationTest`; уведомление «к закрытию», задача «Проверить клиента» и `MembershipScheduler`
  (активация с даты, закрытие по сроку, снятие закончившейся заморозки) остаются с воркерами.
- **Служебный контекст.** Сверка идёт от имени системы: `athletica_core::auth::Actor` (сотрудник или `SystemCtx`,
  аналог `RequestContext`/`SystemRequestContext`; `domain::org::system_ctx` — `SystemContexts.forOrg`). Аудит
  системы — `audit::log_by` с автором «Система». Книга по-прежнему принимает только `EmployeeCtx`.
- **Время.** «Сегодня» — `domain::org::today` момента `Clock`; переходы получают его параметром, момент сторно —
  тоже (в Kotlin — `clock` агрегата).
- Отличия от Kotlin: перехваченный параллельно остаток (`MembershipDebitConflict`) — внутренняя ошибка
  `AppError::Internal` (HTTP 500, воркер повторит); остальное — 1:1, включая неоплаченные занятия без ограничения по
  филиалу (группы задаёт выдача) и аудит `membership`/`update`. Тесты — `memberships::tests` (на примерах
  `DbMembershipsTest`, `DebitReconciliationTest`, `DebtRepaymentTest`, `MembershipExtensionTest`,
  `MembershipFreezeTest`; фикстура `domain::testing::MembershipFixture` под фичей `test-support`),
  `memberships::rules::tests` (`MembershipRulesTest`) и обработчики в `server::memberships::tests`.

Раздел 5 «Финансы», часть c «Продажи и деньги клиента» (задача 9.1) — HTTP-слой
[`crates/server/src/sales.rs`](crates/server/src/sales.rs) (все маршруты `SalesApi`: создание с оплатой, карточка,
оплата, возврат, отмена), домен: `domain::sales` (остаток `Sales` — `lock_active`, переход отмены `Sale::cancel`;
команды `SaleActions` — `return_sale`, `cancel`), `domain::client_payments` целиком (`pay`, `payout`, `adjust`,
`reverse`), `domain::cash_operations` (`CashOperations`: приход, расход, перевод, сторно), из касс и статей —
`domain::cash_accounts::{by_id, ensure_active, ensure_transactions_access, article_by_id, system_article}`; карточка
продажи — `read::sales::detail` (`DbSaleDetailView`; фрагменты `FinanceSql` — `read::finance`). Особенности:

- **Граница с 9.2.** Маршруты над этими операциями (`FinanceApi`) и проекции журнала и ДДС — задача 9.2, часть a
  (ниже); `CashAccountsApi`, `CashArticlesApi`, `OrgBalanceApi`, `ReportsApi` — часть b.
- **Время.** Книга — на момент `Clock` (`Ledger::new(self.clock.now())`); дата возврата и выплаты по нему, «сегодня»
  карточки (кассир отменяет свою оплату, записанную сегодня) — `domain::org::today`.
- **События.** Продажи, оплаты и кассовые операции доменных событий не ставят (как в Kotlin) — тест формата (D12) не
  нужен.
- **Безопасность.** Каждый вход скоупится организацией: продажа, клиент, касса (и доступ к её филиалу), статья,
  сотрудник-контрагент, транзакция сторно; утечек в Kotlin не найдено. Тесты — чужая организация в каждом входе,
  касса недоступного филиала при оплате, сторно и в карточке.
- Отличие от Kotlin: момент отмены продажи (`sales.cancelled_at`) — момент `Clock`, а не `clock_timestamp()` базы
  (бизнес-время только через часы, как `created_at` транзакций книги). Остальное — 1:1: SQL, порядок проверок, коды
  ошибок, тексты (`PAYMENT_HAS_RETURN`, `SALE_NOT_FOUND` карточки — свои тексты, прочее — `ledgerError`).
- Тесты — `sales::tests`, `client_payments::tests`, `cash_operations::tests` на примерах `FinanceTest` (возвраты,
  отмены, конкурентные возврат/оплата и возврат/сторно, кассир и его сегодняшняя оплата, сторно в другом месяце) на
  фикстуре `domain::testing::FinanceFixture`; обработчики и карточка — `server::sales::tests`.

Раздел 5 «Финансы», задача 9.2, часть a «Деньги клиента, кассовые операции, журнал и ДДС» — HTTP-слой
[`crates/server/src/finance/mod.rs`](crates/server/src/finance/mod.rs) (все 14 маршрутов `FinanceApi`: пополнение,
выплата и корректировка аванса, сторно оплат, приход, расход, перевод, сторно операций, лицевой счёт, блок оплаты,
журнал, ДДС и их выгрузки), чтение `read::finance`: `ledger` (`DbClientLedgerView`, `DbClientPaymentOptionsView`),
`journal` (`DbCashJournalView`), `cash_flow` (`DbCashFlowReportView`); фрагменты `FinanceSql` (`money_json`,
`created_today`, `cash_access`, `transaction_cash_access`, `SALE_HAS_RETURN_SQL`) перенесены из `read::sales` в
`read::finance` и ссылаются на параметры по соглашению: `$2` — организация, `$3` — валюта, `$4` — сотрудник.
Особенности:

- **Команды** — доменные операции 9.1 без изменений (`client_payments::{pay, payout, adjust, reverse}`,
  `cash_operations::{record, transfer, reverse}`); корректировка сначала загружает активного клиента
  (`clients.activeById`), как Kotlin. Книга — на момент `Clock`.
- **Нормализация** — в `server`, как в Kotlin: перевёрнутый период — `FINANCE_PERIOD_INVALID` раньше проверки прав,
  страница журнала `limit` 1..100, `offset` ≥ 0, выгрузка — все строки. «Сегодня» журнала (кассир отменяет свою
  сегодняшнюю оплату, `canReverse`) — `domain::org::today` момента `Clock`.
- **Видимость.** Журнал и ДДС — по организации и доступу к кассам (касса без филиала или филиала, доступного
  сотруднику), а не по текущему филиалу, как в Kotlin; лицевой счёт — по всей организации. Каждое соединение SQL
  скоупится организацией; утечек в Kotlin не найдено. Тесты — чужая организация в отборах по кассе, статье, клиенту и
  автору, касса недоступного филиала (в том числе встречная касса перевода).
- **Выгрузки** — `server::export`: колонки, имена файлов (`cash-journal`, `cash-flow`), вид операции — имя
  `LedgerKind` (`PAYMENT`), `Reversed` — `true`/`false`, строки `Opening`/`Closing` ДДС. Тест
  `exports_match_e2e_snapshots` строит данные сценария M20/M21 и сравнивает CSV и лист `Data` книги XLSX (разбор —
  `calamine`, dev-зависимость) со снимками `e2e/scenarios/money/__snapshots__/exports.spec.ts/…` (`include_str!`:
  обновлённый снимок проверяется следующим прогоном); в XLSX текст без апострофа защиты от формул, как в Kotlin.
- Отличий в поведении от Kotlin нет. Проекции читают в соединении без транзакции, как остальные чтения Rust (Kotlin —
  `db.transaction`); журнал делает два запроса («сегодня» и страница). Тесты проекций — в `server::finance::tests`
  (на примерах `FinanceTest`, `FinanceRoutesTest`): данные готовит фикстура `domain::testing::FinanceFixture`, а
  `read` не зависит от `domain`.

Раздел 5 «Финансы», задача 9.2, часть b «Кассы, статьи, баланс организации, отчёты» — HTTP-слой
[`crates/server/src/cash_accounts.rs`](crates/server/src/cash_accounts.rs) (все маршруты `CashAccountsApi` и
`CashArticlesApi`), [`org_balance.rs`](crates/server/src/org_balance.rs) (`OrgBalanceApi`),
[`reports.rs`](crates/server/src/reports.rs) (`ReportsApi`: таблица и выгрузка); домен — справочники в
`domain::cash_accounts` (`save`/`archive` кассы, `save_article`/`archive_article`; аналог `CashAccounts`,
`CashArticles`); чтение — `read::cash_accounts` (`balances`, `articles`; аналог `DbCashAccountBalancesView`,
`DbCashArticlesView`), `read::org_balance::detail` (аналог `DbOrgBalances.current`), `read::reports` (период
`ReportPeriods` и таблица `reportsTable`). Особенности:

- **Аудита и событий нет**, как в Kotlin: справочники касс и статей не пишут журнал действий и не ставят доменных
  событий — тест формата (D12) не нужен.
- **Время.** Начальный остаток кассы — проводка «ввод остатков» книги на момент `Clock`; дата остатка по умолчанию и
  запрет будущей — `domain::org::today` этого момента. «Сегодня» отчётов (конец периода не в будущем) — тоже
  `domain::org::today` момента `Clock`.
- **Баланс организации** читается запросом, без кэша (D18); команды баланса (`adjust`, `replenish`, `charge`) —
  с CLI (14.2), платежами (9.3) и кодами входа кабинета (`charge`, 13.2).
- **Отчёты.** Источников строк в Kotlin нет (`reportTableSources` пуст), поэтому таблица — только период и прошлый
  период «те же числа месяцем раньше», без трейта источника (D7): отчёт со сводкой добавит строки в
  `read::reports::table`. Выгрузка берёт формат из тела (`export::export_file_as`), ячейки `Number` и `Percent`
  (`0.0%` в Excel, доля без экспоненты в CSV, как `BigDecimal.toPlainString`) — в `export.rs`. Книга XLSX сверена со
  снимком e2e M22 разбором архива в тесте (`reports::tests`, dev-зависимость `zip` той же версии, что у
  `rust_xlsxwriter`). Тексты ошибок периода — по-русски при любом языке, как в Kotlin.
- **Безопасность.** Касса, статья, группа статьи и филиал кассы ищутся в организации; касса недоступного филиала —
  `CASH_ACCOUNT_ACCESS_DENIED` при изменении и архиве, в списке её нет (фрагмент `CASH_ACCESS_SQL` —
  `read::finance::cash_access` с номерами параметров); идентификатор кассы или статьи чужой организации — `*_NOT_FOUND`
  без изменения строки. Утечек в Kotlin не найдено.
- Отличий в поведении от Kotlin нет: SQL, порядок проверок, коды ошибок и тексты перенесены 1:1. Тесты — на примерах
  `FinanceTest` («касса с остатком …», «статьи два уровня …», «направление и признак группы …», «касса чужого
  филиала скрыта …»), `ReportPeriodsTest`, `ReportChangeTest`, `ReportsRoutesTest`: `domain::cash_accounts::tests`,
  `read::reports::tests`, `server::{cash_accounts, org_balance, reports}::tests`.

Раздел 5 «Финансы», задача 9.3 «Платежи и вебхук ЮKassa» — HTTP-слой
[`crates/server/src/payments.rs`](crates/server/src/payments.rs) (`PaymentsApi`: `payments/initiate`; вебхук
`POST /api/checkout/yookassa` вне спеки, без аутентификации), домен `domain::payments` (трейт шлюза `PaymentGateway`,
запись платежа `create`, подтверждение `confirm` — аналог `DbPayments`, `ConfirmPayment`), пополнение баланса
`domain::org_balance::replenish` (из `DbOrgBalance` только оно: `adjust` и `charge` — с разделами, которые их
вызывают), адаптер ЮKassa [`crates/server/src/yookassa.rs`](crates/server/src/yookassa.rs) (`reqwest`, таймауты
10 с / 5 с, как `createYookassaHttpClient`). Особенности:

- **Подлинность уведомления.** ЮKassa уведомления не подписывает, Kotlin не проверяет ни подпись, ни IP: телу не
  доверяем, платёж запрашивается у шлюза (`GET /payments/{id}`, идентификатор — один сегмент пути), зачисляется
  только оплата со статусом `succeeded` и той же суммой и валютой. Неразборчивое тело — 400 без обращения к шлюзу,
  событие кроме `payment.succeeded` — 200; повтор, неизвестный и не подтверждённый шлюзом платёж — 200
  (`PAYMENT_ALREADY_PROCESSED`, `PAYMENT_NOT_CONFIRMED` — в лог); сбой шлюза или зачисления — 500, чтобы ЮKassa
  повторила доставку. Тело ответов 200 и 400 пустое, 500 — `ErrorResponse` `INTERNAL_ERROR`, как `StatusPages`.
- **Ровно одно зачисление.** Отметка оплаты (`UPDATE … WHERE status = 'pending'`) и запись в журнал баланса — одна
  транзакция; параллельное уведомление ждёт блокировку строки платежа и после фиксации первого получает
  `PAYMENT_ALREADY_PROCESSED`. Журнал баланса пишется под тем же `pg_advisory_xact_lock`, что у Kotlin, — записи
  двух серверов идут по очереди. Платёж ищется по паре шлюз + идентификатор без организации, зачисление — на баланс
  организации платежа (служебный контекст `domain::org::system_ctx`, тексты — русские).
- **Инициация.** Право `CAN_MANAGE_ORG_BALANCE` и положительная сумма проверяются до шлюза; платёж у шлюза
  создаётся вне транзакции базы (ключ идемпотентности — UUID v7), затем ожидающая транзакция и аудит
  `payment_transaction`/`create` (`{"amount","currency","externalId"}`). Событий раздел не ставит.
- **Время.** Момент подтверждения (`confirmed_at`) — `self.clock.now()`.
- **Конфигурация** — те же `YOOKASSA_SHOP_ID`, `YOOKASSA_SECRET_KEY`, `YOOKASSA_RETURN_URL`, `YOOKASSA_API_URL` (на
  стенде e2e — WireMock `http://wiremock:8080/yookassa`, те же заглушки); release-сборка без `YOOKASSA_SECRET_KEY`
  не стартует, как Kotlin. `YOOKASSA_TEST_MODE` не читается: Kotlin его хранит, но не использует.
- Тесты — шлюз-заглушка трейта (`server::payments::tests`: повтор, поддельное и неизвестное уведомление, другая
  сумма, сбой шлюза и зачисления, два параллельных вебхука), `domain::payments::tests` (на примерах
  `DbPaymentsTest`, `ConfirmPaymentTest`, `InitiatePaymentTest`; параллельное подтверждение — с блокировкой),
  `domain::org_balance::tests` (`OrgBalanceReplenishTest`), адаптер — на локальном HTTP-сервере
  (`server::yookassa::tests`, `YookassaPaymentGatewayTest`); к ЮKassa тесты не обращаются.
- Отличия от Kotlin — только на негодных ответах шлюза: сумма ЮKassa в экспоненциальной записи (`1e3`) — сбой
  шлюза (500), `BigDecimal` её разбирает; кодирование экзотических символов идентификатора платежа в пути — по
  правилам крейта `url`, а не Ktor (`/`, пробел, кириллица кодируются одинаково); идентификатор `.` или `..` —
  платёж неизвестен шлюзу (200) без запроса: `url` отбросил бы такой сегмент и запросил список платежей.
- **nginx.** Раздел 5 (9.1–9.3) переключён на Rust (задача 9.4) одной regex-`location`
  `^/api/(tariffs|memberships|sales|finance|org-balance|reports|payments|checkout/yookassa)(/|$)`: все 43 пути спеки
  под этими префиксами есть в роутере с теми же методами, путей других разделов под ними нет (`org-balance` не
  попадает в `org(/|$)` раздела 2; `client-app/balance` и `client-app/memberships` кабинета — другой префикс и другой
  server-блок). Вебхук ЮKassa — точным путём в server-блоке `app.${DOMAIN}`, где он обслуживался и раньше: адрес
  уведомлений в панели ЮKassa не меняется. Раньше все пути раздела шли общей `location /api/` без лимитов частоты и
  своих таймаутов, так что переносить нечего. Воркеры раздела (`DebitReconciliation`, `MembershipScheduler`,
  уведомление «к закрытию») работают в процессе Kotlin по таблицам, а не через HTTP; доменных событий раздел не
  ставит ни в Kotlin, ни в Rust, так что формат outbox переключением не затронут.

Раздел 6 «Задачи и коммуникации», задача 10.1 «Задачи и уведомления» — HTTP-слой
[`crates/server/src/tasks.rs`](crates/server/src/tasks.rs) (все маршруты `TasksApi` и `NotificationsApi`), агрегат
`domain::tasks` (аналог `DbTasks`, `DbTask`, `TaskState`: создание сотрудником или системой — `Actor`, правка, статусы,
исполнитель, вложения, `complete_by_system`), уведомления `domain::notifications` (все виды `NotificationContent`,
запись, уведомления сотрудника, прочтение — как `DbNotifications`), чтение `read::tasks` (список и карточка
`TaskDetailRow`). Особенности:

- **Видимость** — в проекциях, как в Kotlin: без `CAN_VIEW_ALL_TASKS` — свои задачи (исполнитель или автор) и все без
  исполнителя, «только мои» — только свои; карточка — та же видимость, иначе `TASK_NOT_FOUND`. Филиалов у задач нет:
  скоуп — организация. Команды проверяют права в агрегате (`CAN_MANAGE_TASKS`, автор или исполнитель; неназначенную
  задачу можно только взять себе — захват не перезапишет параллельно назначенного, `TASK_ALREADY_ASSIGNED`).
  Права на запись от видимости не зависят: сотрудник с `CAN_MANAGE_TASKS` без `CAN_VIEW_ALL_TASKS`, зная id чужой
  назначенной задачи, меняет её массовыми командами (`status`, `assign`, `unassign`); одиночные (`update`, `attach`,
  `detach`) откатываются — карточка после изменения отвечает `TASK_NOT_FOUND`. Так же в Kotlin; спеки `tasks` и
  `employee-permissions` этого не запрещают, поэтому перенесено 1:1.
- **Чужая организация** — клиент (создание и правка), исполнитель, файл вложения, задача и уведомление ищутся в
  организации запроса: `CLIENT_NOT_FOUND`, `EMPLOYEE_NOT_FOUND`, `UPLOAD_NOT_FOUND`, `TASK_NOT_FOUND`, чужое
  уведомление не видно и не отмечается. Новых утечек в Kotlin не найдено (клиент и файл исправлены раньше).
- **Формат `notifications.content`** — запись kotlinx с `kind`; пишут и читают обе реализации, пока уведомления
  ставят воркеры Kotlin. Эталоны каждого вида — [`crates/domain/testdata/notifications`](crates/domain/testdata/notifications):
  Rust — `notifications::tests`, Kotlin — `RustNotificationContentTest`.
- **Аудита и событий нет**, как в Kotlin. **Время** — создание, завершение, `updated_at` и прочтение уведомления —
  `self.clock.now()`.
- **Ссылки на вложения** карточки подписывает `FileStorage` после фиксации транзакции (`AppState::upload_response`).
- Остаются воркерам и другим разделам: системные задачи «Проверить клиента» и «Закрыть журнал» (раздел 14), задачи
  кабинета (раздел 7); уведомления «к закрытию» (14), `email_confirmed` (13) —
  в Rust пока только читаются; `client_app_login_suspended` с 13.2 создаёт оплата входа в кабинет. Отличий в поведении от Kotlin нет: SQL, порядок проверок, коды и тексты (ошибки
  задач — по-русски при любом языке, кроме `CLIENT_NOT_FOUND` при создании) перенесены 1:1.

Раздел 6 «Задачи и коммуникации», задача 10.2 «Переписка и каналы» — HTTP-слой
[`crates/server/src/messaging.rs`](crates/server/src/messaging.rs) (`MessagingApi`: диалог, отправка, прочтение,
«Входящие», разбор чатов) и [`crates/server/src/channels.rs`](crates/server/src/channels.rs) (`ChannelsApi`, слияние
частичного изменения `merged_into` и проверка у провайдеров `ProviderChannelConfigVerifier`); адаптеры
[`telegram.rs`](crates/server/src/telegram.rs) (`getMe` через прокси `TELEGRAM_PROXIES` с перебором по кругу) и
[`smsaero.rs`](crates/server/src/smsaero.rs) (`auth`, поиск подписи по страницам); домен — `domain::channels`
(интеграции, связки, чаты, трейт `ChannelConfigVerifier`), `domain::conversations`, `domain::deliveries` (outbox),
`domain::inbound` (входящие и разбор), `domain::messaging` (`send_message`, `mark_conversation_read`), конфиг вида
канала и правило адресации — `athletica_core::messaging`, тексты ошибок и бота — `i18n::messaging`; чтение —
`read::messaging`, `read::channels`. Особенности:

- **Outbox (D12).** Отправка пишет `messages` (`OUTBOUND`, автор `EMPLOYEE`) и `message_deliveries` (`PENDING`,
  0 попыток, адрес получателя уже разрешён) в одной транзакции с моментом `Clock`; JSON-payload у outbox сообщений
  нет — его забирает диспетчер доставок `workers::messages` (текст — из `messages.body`). Формат строк сверяют эталон
  [`testdata/messaging/outbound.json`](crates/domain/testdata/messaging/outbound.json), тест
  `domain::messaging::tests::send_writes_outbox_rows_like_kotlin` (`to_jsonb` строк против эталона) и Kotlin
  `RustOutboxRowsTest` (эталонные строки доставляет `pollOnce`, запись Kotlin совпадает с эталоном). Конфиг канала
  в `channel_integrations.config` — формат kotlinx `Json` (дискриминатор `type`, пустое имя бота не пишется): так
  записаны уже существующие каналы.
- **Секреты.** Список каналов отдаёт токены и ключи маской (`••••` и 4 последних символа от 12 символов), пароль SMSC
  не отдаёт; в журнал действий — только имя и вид канала; `Debug` конфига и прокси секреты маскирует; ошибки `reqwest`
  пишутся `without_url` (в адресе Bot API — токен), SMS Aero — с email без ключа. Проверка у провайдера — до
  транзакции; при изменении — только если учётные данные изменились, не переданный секрет берётся из сохранённого.
- **Чужая организация.** Каждый вход ищет канал, клиента, чат и беседу в организации контекста: чужой канал —
  `CHANNEL_NOT_FOUND`, чужой клиент при отправке — `CLIENT_HAS_NO_CONTACT`/`CLIENT_NOT_LINKED` без записи, при
  разборе чата — `NOT_FOUND`; удаление чужого канала «успешно» ничего не меняет, как в Kotlin. Утечек нет.
- **Время.** Моменты сообщения и доставки — `self.clock.now()`; `channel_bindings.last_inbound_at` —
  `clock_timestamp()`, как у Kotlin-поллера (служебная отметка, по ней выбирается последний чат клиента).
- **Ошибка Kotlin, исправленная в обеих реализациях.** `AuditChannelIntegrations` собирал снимок журнала
  интерполяцией: имя канала с кавычкой ломало `jsonb` (создание и изменение падали с `INVALID_VALUE`) и позволяло
  дописать в запись свои поля, а обычное имя писалось как `NonBlankName(value=…)`. Теперь снимок — `buildJsonObject`,
  в Rust — `json!`; тесты `AuditChannelIntegrationsTest`, `domain::channels::tests` и e2e N08 (снимок запишет
  10.3). Старые записи с `NonBlankName(value=…)` читаются как были: журнал отдаёт `data` текстом, а имя субъекта
  берёт из `channel_integrations`.
- **Отличия от Kotlin.** `reqwest` вместо OkHttp: SOCKS5 — `socks5h` (имя хоста разрешает прокси, как OkHttp), логин
  и пароль прокси декодируются так же (`%XX`, `+` — пробел); для `auth` и поиска подписи SMS Aero таймаут и
  недоступность одинаково дают `SMS_AERO_UNAVAILABLE`, как в Kotlin (`NoResponse` нужен только отправке).
- **Воркеры** раздела (диспетчер доставок, транспорты, опрос Telegram) перенесены в 14.1b — раздел «Воркеры» ниже;
  до 14.4 очереди обрабатывает Kotlin.
- Тесты — на примерах `SendMessageTest`, `ConversationReadTest`, `InboundTest`, `ChannelEnabledTest`,
  `TelegramBotUniquenessTest`, `DbChannelBindingsTest`, `DbChannelChatsTest`, `UpdateChannelTest`,
  `ProviderChannelConfigVerifierTest`, `SmsAeroApiTest`, `TelegramBotApiTest`, `TelegramProxyTest`, `DbInboxViewTest`,
  `DbClientChannelsViewTest`, `DbTriageChatViewTest`, `DbChannelListViewTest`; провайдеры — локальный HTTP-сервер,
  к Telegram и SMS Aero тесты не обращаются.
- **nginx.** Раздел 6 (10.1–10.2) переключён на Rust (задача 10.3) одной regex-`location`
  `^/api/(tasks|notifications|messaging|channels)(/|$)`: все 25 путей спеки под этими префиксами (`TasksApi`,
  `NotificationsApi`, `MessagingApi`, `ChannelsApi`) есть в роутере с теми же методами, путей других разделов под
  ними нет (`assistant/messages/send` — другой префикс; кабинет — другой server-блок), прежние `location` путей
  раздела не задевают. Вебхуков у раздела нет: Telegram опрашивается (`getUpdates`), SMS-провайдеры входящих не
  шлют. Воркеры раздела — `MessageDispatcher`, транспорты, опрос Telegram, системные задачи и уведомления — работают
  в процессе Kotlin по строкам, которые пишет Rust (формат outbox сверен эталоном `outbound.json`). Раньше пути шли
  общей `location /api/` без лимитов частоты и своих таймаутов, так что переносить нечего.

Раздел 8 «Ассистент и справка», задача 12.1 «Клиент LLM» —
[`crates/server/src/assistant/provider/`](crates/server/src/assistant/provider/) (аналог `assistant/provider/` Kotlin
поверх Koog 1.3, design.md: свой клиент на reqwest). Ассистент, его инструменты, хранилище и импорт — задача 12.2
(ниже). Состав:

- **Модель** — трейт `ChatModel` (запрос — сообщения, инструменты, предел токенов). Реализации: `openai::OpenAiModel`
  (Chat Completions; варианты OpenAI, OpenRouter, DeepSeek — адрес, путь, поле предела `max_completion_tokens` или
  `max_tokens`, `thinking: disabled` у DeepSeek в ходе ассистента) и `anthropic::AnthropicModel` (Messages,
  `x-api-key`, `anthropic-version: 2023-06-01`). Изображения (распознавание фото) — `image_url` с data URL и блок
  `image` base64, как у Koog. Выбор — `provider::connect` по тем же `AI_PROVIDER`, `AI_MODEL`, `AI_API_KEY`,
  `AI_BASE_URL` и `AI_RECOGNITION_*` (`Config::assistant`, `Config::recognition`; новых переменных нет): неполная
  настройка или неизвестный провайдер — без модели с предупреждением, `AI_BASE_URL` — только для `openai`. Таймауты
  Koog: соединение 60 с, запрос 900 с.
- **Сообщения** `Message`/`Part` сериализуются форматом kotlinx `List<Message>` Koog (`provider_history` в базе):
  история, записанная Kotlin, читается Rust, и наоборот; рассуждения и прочие неизвестные части читаются как
  `Part::Unsupported` и в запрос не уходят. Метаданные сообщений — системное время (исключение `check-clock`).
- **Ход** — `runner::run` (аналог `AssistantRunner` со стратегией `singleRunStrategy` Koog): инструкция слово в
  слово, последние 8 обменов истории, до 6 обращений к модели и 6 вызовов инструментов, ответ модели не длиннее
  `max_tokens * 8` символов JSON, текст — 8000 (`ASSISTANT_STEPS`/`ASSISTANT_OUTPUT` в журнал), вызовы по очереди.
  Инструменты — трейт `Tools`; результат — строка JSON, бизнес-ошибка (`AppError`, кроме `Internal`) —
  `{"error": код}`, негодные аргументы, сбой и неизвестный инструмент — тексты ошибок Koog с `isError`. Вызовы
  инструментов, которых нет в ходе, уходят модели текстом (`MissingToolsConversionStrategy` Koog), чтение справки
  не сохраняется в истории.
- **Сценарная модель** — `scripted::ScriptedModel` (только тесты): ходы по очереди, последний повторяется, без ходов —
  «Ответ заглушки», как `stubLlm` стенда; тест `stand_scenario_model` проводит ход через настоящий OpenAI-клиент по
  `AI_*` из `e2e.env` на заглушке с семантикой WireMock-стабов (`/v1/chat/completions`, `Bearer e2e`).
- **Паритет.** Фикстура [`tests/fixtures/kotlin_llm.json`](crates/server/tests/fixtures/kotlin_llm.json) :
  тела запросов Koog всех четырёх провайдеров на одном ходе с
  вызовами (включая неизвестный инструмент и прежнюю историю), ответы, истории и запрос распознавания фото; тест
  `runner::tests::turns_match_kotlin` повторяет ход и сверяет тела, заголовки, текст и историю.
- **Отличия от Kotlin.** `Content-Type: application/json` у всех провайдеров (Koog шлёт `text/plain`, кроме DeepSeek);
  одна JSON Schema аргументов на оба протокола (Koog строит схему Anthropic сам и добавляет вложенным объектам
  `additionalProperties: false`); ответы с рассуждениями (`reasoning_content`, блок `thinking`) — без части рассуждений
  (рассуждения не включаются); бизнес-ошибка инструмента превращается в JSON в цикле, а не в каждом инструменте.
  Исправлена ошибка Kotlin: у Anthropic копия модели с другим пределом токенов не совпадает с ключом
  `modelVersionsMap`, и Koog отвечает «Unsupported model» — ход с вложениями (4096 токенов) и распознавание фото
  с провайдером `anthropic` в Kotlin не работают, в Rust работают.


Задача 12.2 «Ассистент» — [`crates/server/src/assistant/`](crates/server/src/assistant/) (аналог пакета `assistant`
Kotlin): `AssistantApi` (все 8 маршрутов) поверх `AssistantService` в `AppState::assistant`; модель хода и
распознавания подключаются по `AI_*` и `AI_RECOGNITION_*` (`provider::connect`). Состав:

- **Хранилище** (`storage.rs`, `AssistantStorage`) — SQL Kotlin запрос в запрос: настройки и квота (блокировка строки
  настроек), личные диалоги, приём хода с резервом квоты, история восьми обменов, сроки хода (45 с, с вложениями —
  180 с) с просрочкой при каждой блокировке диалога, одна ожидающая карточка на обе таблицы черновиков. «Сейчас» и
  «сегодня» — часы `AppState`. JSON-колонки (`blocks`, `attachments`, `provider_history`, `payload`, `receipt`,
  `assistant_import_sources.data`) совместимы в обе стороны: Rust читает записи kotlinx без значений по умолчанию,
  Kotlin — записи Rust с `null` и пустыми списками.
- **Доступ.** Каждая команда и каждый инструмент — своя короткая транзакция с перечитанным сотрудником
  (`auth::employee_actor`): активность и `CAN_USE_ASSISTANT` (`ASSISTANT_FORBIDDEN`), подключение
  (`ASSISTANT_UNAVAILABLE`), включённость (`ASSISTANT_DISABLED`); настройки — только актуальному активному владельцу.
  Диалог и карточки ищутся по организации и сотруднику в том же SQL (`ASSISTANT_DIALOG_UNAVAILABLE`), вложения — только
  загрузки этого пользователя, не привязанные к клиенту, сотруднику, документу или задаче. Дубли импорта ищутся только
  среди клиентов своей организации (тест с клиентом другой организации с тем же телефоном и ФИО). Утечек в Kotlin
  проверка не нашла.
- **Инструменты** (`tools.rs`): `help_article`, `prepare_client`, `save_client`, `prepare_import`, `save_import`.
  Имена, описания и JSON Schema аргументов сняты с Koog в [`tools.json`](crates/server/src/assistant/tools.json)
  (фикстура `kotlin_assistant_tools.json`, тест `tools::tests::descriptors_match_kotlin`). Ошибка `prepare_client` —
  `{"error": код, "field": сообщение}`, прочих — `{"error": код}`; карточка для модели — без значений по умолчанию,
  как `Json.encodeToString` Kotlin. Сохранить карточку можно только из завершённого прежнего обмена.
  Обоим провайдерам уходит одна схема — OpenAI-форма Koog (`anyOf` с `null`, без `required` вложенных объектов).
  Anthropic принимает её: `input_schema` — произвольная JSON Schema с `"type": "object"` на верхнем уровне, ограничения
  на `anyOf` есть только у strict-инструментов, а их ассистент не объявляет. Koog шлёт Anthropic свою форму
  (`"type": ["string", "null"]` и `required` у контактов и колонок); разница — только в подсказке модели: аргумент
  без обязательного поля всё равно отклоняет разбор.
- **Импорт** (`imports/`): тип вложения по сигнатуре, набор (одна таблица или до 10 фото), CSV — лексер импорта
  клиентов (`read::client_import::csv_records`), XLSX — `calamine`, фото — `PhotoRecognizer` (запрос Koog, у Anthropic
  8192 токена); строки применяются ко всем строкам источника без модели (`rows.rs`: ФИО по частям, пол по колонке, имени
  и умолчанию, контакты с подписями, доп. поля, исправления и исключения строк, дубли по телефону и ФИО), карточка и
  сводка для модели — `drafts.rs`; перед записью дубли проверяются заново (`ASSISTANT_IMPORT_DRAFT_STALE`).
- **Справка** — набор задачи 12.3 (`help::contents` — оглавление в инструкции модели, `help::article` — инструмент
  `help_article`); набор один на все организации, данных организации в нём нет.
- **Тесты** — `assistant::tests` (DB, сценарная модель, хранилище файлов в памяти: настройки и права, перечитывание
  сотрудника, карточка клиента с исправлением и подтверждением в следующем обмене, занятость и просрочка хода, квота и
  сбой провайдера, чужие диалог, карточка и загрузка, импорт CSV до создания клиентов, фото и негодные вложения без
  расхода квоты, справка вне истории, 401 без токена) и модульные тесты `imports/*`, `client_drafts`, `tools`.
- **Таймауты.** Своих таймаутов запроса у сервера нет; ход ограничен сроком хода минус 5 с (с вложениями — 175 с),
  это меньше `proxy_read_timeout 190s` у `/api/assistant/`.
- **Отличия от Kotlin.**
  - Ход после приёма идёт отдельной задачей (`tokio::spawn`): обрыв соединения не прерывает его, ответ сохраняется
    в диалоге и виден в `dialogs/current`. Kotlin при отмене запроса завершает ход кодом `ASSISTANT_INTERRUPTED`. Ход,
    прерванный остановкой процесса, остаётся `processing` до срока и при следующей блокировке диалога получает
    `ASSISTANT_TIMEOUT` (не дольше 45 / 180 с).
  - ID диалогов, сообщений, источников и черновиков импорта — UUIDv7 (Kotlin — v4).
  - XLSX читает `calamine`, а не fastexcel: книга загружается целиком (файл не больше 10 МиБ), предел строк
    проверяется после чтения листа. Строки совпадают с Kotlin на книгах fastexcel из тестов Kotlin и на типовых ячейках
    (логические, дробные и отрицательные числа, проценты, разделители разрядов, даты встроенным и пользовательскими
    форматами, дата со временем, время, число-текст) — фикстура `tests/fixtures/kotlin_assistant_xlsx/`, тест `imports::files::tests::reads_kotlin_xlsx_fixtures_like_kotlin`. Дату по
    формату ячейки `calamine` определяет своими правилами: на экзотических пользовательских форматах результат может
    разойтись. Число больше 2⁵³ читается через `f64` (Kotlin — `BigDecimal`), телефоны короче.
  - Число доп. поля в `prepare_client` — конечное `f64` с пробелами по краям: `NaN`, бесконечность, суффиксы `d`/`f` и
    шестнадцатеричная запись — `ASSISTANT_VALIDATION`. Kotlin (`toDoubleOrNull`) принимает их, а `NaN` и бесконечность
    роняют запись карточки kotlinx — сбой хода.
  - Внутренний сбой во время хода (база, хранилище) — `ASSISTANT_PROVIDER_FAILURE`, как любое исключение не-`AppError`
    в Kotlin; в журнал пишется вид сбоя (`internal`, `status 500`, `timeout`, `ASSISTANT_STEPS`,
    `recognition_format`), а не имя класса.
  - Определения доп. полей в инструкции модели — `CustomFieldDefinition::compact_json`; порядок ключей может
    отличаться от kotlinx.

Раздел 8, задача 12.3 «Справка» — [`crates/server/src/help.rs`](crates/server/src/help.rs) (аналог `HelpArticles` и
`HelpRoutes`): статьи для сотрудников — [`resources/help/{ru,en}/`](resources/help/) (`index.json` — оглавление,
`<id>.md` — статья, первая строка `# Заголовок`), встроены в бинарник `include_dir`. `GET /api/help/list` — разделы
и статьи в порядке `index.json` на языке `Accept-Language`, `GET /api/help/article?id=` — статья, неизвестная —
400 `HELP_ARTICLE_NOT_FOUND`. Набор читается при сборке маршрутов; нецелостный (нет файла или заголовка, статья
повторяется, состав языков различается) — паника на старте, как исключение `HelpArticles` в Kotlin. Ассистент (12.2)
читает тот же набор через `help::contents` и `help::article`. Тесты `help::tests` переносят `HelpArticlesTest` и
`HelpRoutesTest` и строже их: в `help/` нет файлов и каталогов вне оглавления (не только `.md`), оглавления языков
совпадают по разделам и порядку статей, а не только по набору. Новый файл без правки `index.json` попадает в
бинарник лишь после пересборки крейта (include_dir отслеживает только встроенные файлы).

**nginx раздела 8.** Раздел переключён на Rust (задача 12.4): прежняя prefix-`location /api/assistant/` теперь ведёт
на `server` с тем же `proxy_read_timeout 190s` (ход с вложениями — до 180 с, см. «Таймауты» выше; тело — общий
`client_max_body_size 11m` блока `app`), справка — regex-`location` `^/api/help/`. Все 10 путей спеки
(8 `AssistantApi`, 2 `HelpApi`) есть в роутере с теми же методами, путей других разделов под префиксами нет. Фоновых
задач у раздела нет. Переменные `AI_*` и `AI_RECOGNITION_*` `server` получает из общего якоря `&server-env`
прод-compose; на стенде e2e обе реализации ходят в одну заглушку LLM WireMock (`AI_BASE_URL` из `e2e.env`).

Раздел 7 «Кабинет клиента», задача 11.1 — HTTP-слой [`crates/server/src/client_app.rs`](crates/server/src/client_app.rs)
(все маршруты `ClientAppApi` — данные кабинета, «Подключить» / «Это не я», «Не придём», загрузка справки, политика —
и `ClientAppAdminApi` — управление из CRM), домен `domain::clientapp` (доступы с переходами по статусам, настройка с
аудитом, `admin` — аналог `ClientAppAdmin`, `connections` — `ClientAppConnections` и `ClientAppAccountDeletion`,
`notices` — «Не придём»), загрузка справки клиентом — `medical_certificates::accept_client_upload`, чтение —
`read::clientapp` и `read::clientapp_admin`. Особенности:

- **Подключённый доступ в том же SQL.** Профиль собирает `auth::client_profile` (`CLIENT_NOT_FOUND`), и каждая проекция
  профиля ещё раз проверяет `EXISTS (CONNECTED_ACCESS_IDS)` в каждом своём запросе: подделанный `ClientProfileCtx` (чужой
  клиент, приглашённый / «это не я» / отключённый доступ, клиент в архиве, другая организация, выключенный кабинет,
  удалённый аккаунт) получает `CLIENT_NOT_FOUND` во всех шести проекциях — тест
  `read::clientapp::tests::every_view_checks_connected_access_in_sql`. Отличие от Kotlin: там вторые запросы
  абонементов, расписания и посещений полагаются на `TODAY_SQL` той же транзакции, здесь условие есть и в них. Утечки
  данных другой организации в Kotlin нет, поэтому он не менялся. «Не придём» проверяет, что клиент на занятии
  (`IN_SESSION` в `athletica_core::auth`: строка журнала или действующая запись в группу на дату занятия).
- **Событий нет** (D12): кабинет пишет аудит (настройка `client_app_settings`, доступы `client_app_access` с
  `notifiedVia` — id канала, как в Kotlin), задачи системы («Проверьте номер телефона», «Подтвердите медицинскую
  справку» — не больше одной открытой) и outbox приглашений — одно сообщение `SYSTEM` и доставки на каждый номер
  `+цифры`. Каждый сценарий с записью в тестах проверяет, что `domain_events` пусты.
- **Время.** Приглашения, переходы, «Не придём», активность (`touch` не чаще раза в 5 минут) и задачи — `self.clock.now()`;
  «сегодня» проекций — `TODAY_SQL` по `:now` в поясе организации.
- **Настройки.** `CABINET_PUBLIC_URL` (ссылка в приглашении) и `CLIENT_APP_DEBT_THRESHOLD` (порог долга, рубли, точно
  до копейки и больше нуля — иначе сервер не стартует) — из того же окружения, что Kotlin. Из `VerificationBilling`
  перенесён только расчёт «баланс выше минус порога» (`admin::solvent`); оплата входа — `clientapp::billing` (13.2).
- **Справка из кабинета.** Как в Kotlin — две транзакции: проверка настройки, файл в хранилище, затем запись `uploads`
  с автором-аккаунтом, справка на проверке и задача (настройка, выключенная между ними, — `MEDICAL_CERTIFICATES_DISABLED`).
  Отличие от Kotlin: вторая транзакция ещё раз проверяет подключённый доступ (`CONNECTED_ACCESS_IDS`), и доступ,
  отключённый за время загрузки файла, получает `CLIENT_NOT_FOUND` — команда кабинета не пишет по устаревшей проверке.
  Kotlin не менялся: утечки данных нет, а он уходит.
  Тип файла — по сигнатуре (JPEG, PNG, PDF, HEIC/HEIF), больше 10 МБ — `INVALID_FILE`; тело запроса кабинета — до 50 МиБ
  (`DefaultBodyLimit`), чтобы большой файл получил `INVALID_FILE`, а не отказ разбора формы. До сервера тело режет
  nginx: в блоке `clients.${DOMAIN}` `client_max_body_size` не был задан (1 МБ по умолчанию), и фото справки больше
  1 МБ получало 413 от nginx — и у Kotlin, и у Rust. Спека `medical-certificates` обещает файл до 10 МБ, поэтому при
  переключении 11.2 блоку кабинета задано `11m`, как блоку `app`; ловит e2e C14.
- **Политика обработки данных** — [`resources/client-app/privacy-policy.md`](resources/client-app/privacy-policy.md),
  встроена `include_str!`; единственная копия, Kotlin читает её же (см. «Справка», задача 12.3).
- **`ClientAppAuthApi`** (вход, сеансы `/api/client-app/sessions*`, удаление аккаунта `/api/client-app/account/delete`)
  — один сгенерированный трейт, перенесён задачей 13.2 (раздел 9 ниже); при переключении 11.2 на Kotlin остались
  `/api/client-app/auth/`, `/api/client-app/sessions` и `/api/client-app/account/` — их переключает 13.3.
- Тесты — на примерах `ClientAppViewsTest`, `ClientAppScheduleViewTest`, `ClientAppVisitsViewTest`,
  `ClientAppMembershipsViewTest`, `ClientAppMedicalCertificateViewTest`, `DbClientAppAccessesTest`, `ClientAppAdminTest`,
  `ClientAppConnectionsTest`, `DbClientAppAbsenceNoticesTest`, загрузки из `MedicalCertificateActionsTest`; общая фикстура
  SQL-вставками — `athletica_core::testing::clientapp` (ей пользуются и `read`, и `domain`).
- **nginx.** Раздел 7 переключён на Rust (задача 11.2) двумя regex-`location`: в server-блоке `clients.${DOMAIN}`
  `^/api/client-app/(absence-notices|balance|connect|home|invitations|medical-certificate|memberships|not-me|privacy-policy|profiles|schedule|visits)(/|$)`
  — все 14 путей `ClientAppApi`, в server-блоке `app.${DOMAIN}` `^/api/client-app-admin/` — все 8 путей
  `ClientAppAdminApi` (с хоста кабинета он, как и раньше, — 404). Сверено скриптом по спеке, роутеру и правилам выбора
  `location` в prod и dev: в Rust уходят ровно эти 22 пути с теми же методами; 11 путей `ClientAppAuthApi` —
  `auth/` (`request-code` и `request-call` с зоной `client_app_auth`, `login` и `mobile/login` с `client_app_login`,
  `refresh`, `mobile/refresh`, `logout`), `sessions*` и `account/delete` — остаются на Kotlin с прежними
  `location` и лимитами до 13.3; выбор `location` у путей других разделов не изменился. Пути кабинета через хост
  `app.${DOMAIN}` (общая `location /api/`) по-прежнему идут на Kotlin: клиенты кабинета ходят только на
  `clients.${DOMAIN}`. Блоку кабинета задан `client_max_body_size 11m` (справка до 10 МБ, см. выше). Мобильные
  кабинеты в dev ходят через dev-nginx (порт 8090, `deploy/DEPLOY.md`, раздел 9). Своих воркеров у раздела нет;
  приглашения доставляет `MessageDispatcher` Kotlin по outbox, который пишет Rust.

Раздел 9 «Аутентификация», задача 13.1 — HTTP-слой [`crates/server/src/auth/api.rs`](crates/server/src/auth/api.rs)
(все маршруты `AuthApi`: вход, выбор филиала, регистрация, обновление токенов, смена филиала, выход, сеансы,
подтверждение почты, восстановление пароля; `/api/auth/me*` — `ProfileApi` раздела 2), домен `domain::auth`
(проверка пароля с блокировкой входа, `sessions`, `email_verifications`, `password_resets`, `sign_up` с посевом
справочников), выпуск токенов — `auth::jwt::Jwt`. Особенности:

- **Те же токены.** `Jwt::access_token` / `refresh_token` подписывают HS256 сами (`hmac`/`sha2`): заголовок, порядок
  claims и base64url как у auth0 java-jwt, поэтому строки побайтно совпадают с выданными Kotlin
  (`tests/auth.rs::rust_signed_tokens_equal_kotlin_tokens` по `kotlin_auth.json`) — Kotlin принимает токены Rust без
  отдельной фикстуры, а Rust обновляет refresh токен Kotlin (тест рядом). Cookie — запись Ktor
  `renderSetCookieHeader` (`…; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING`); `Secure` выключен только в
  отладочной сборке (`AppState::secure_cookies`), как `developmentMode` у Kotlin.
- **Время.** Сроки токенов, сессий, окна гонки refresh (60 с), блокировки входа (10 неудач за 15 минут) и ссылок из
  писем — системное время (`system_now`), как в Kotlin; уведомление «Почта подтверждена» — бизнес-часы. Неизвестный
  логин проверяется по фиктивному хешу (`DUMMY_HASH`), неудача засчитывается отдельной транзакцией
  (`countingFailures`). Лимиты частоты `/api/auth/…` остаются в nginx (см. «nginx раздела 9» ниже).
- **Outbox.** Письма сброса пароля и подтверждения почты — в `org_emails`; формат сверяет
  `tests/org.rs` с `kotlin_section2.json` (генератор дополнен письмом сброса). Доменных событий раздел не ставит.
- **Смена филиала.** `switch-branch` (и вход) принимает только филиал из доступных сотруднику в его организации
  (`domain::auth::switch_branch`). Kotlin при доступе ко всем филиалам пропускал любой id, в том числе филиал чужой
  организации; утечка между организациями исправлена в обеих реализациях (`DbAuth.switchBranch`, тест
  `AuthSessionsRoutesTest`). Аудит входа и выхода пишет домен (`domain::auth::login` / `logout`), как `AuditAuth`.
- **Отличие от Kotlin: проверка почты при регистрации** — перенос `InternetAddress(…, strict = true)` с
  `validate()`; редкие формы RFC 822, которые jakarta разбирает отдельно (`route-addr` `@a:x@y`, группы `g:x@y;`),
  Rust отвергает с `INVALID_EMAIL`. Обычные адреса и адреса с локальной частью в кавычках проверяются одинаково.
- **Демо** (`DEMO_MODE=true`, задача 14.2) — [`crates/server/src/demo/`](crates/server/src/demo/), аналог `demo/` Kotlin:
  `sign-up` наполняет новую организацию профилем `small` синхронно в транзакции регистрации от имени владельца
  (`DemoAuth`, `ownerContext`, `DemoData`, `DemoTimestamps`); сбой наполнения откатывает регистрацию целиком.
  Наполнение пишет доменными операциями Rust (агрегаты, аудит, события outbox в формате Kotlin) с деловой датой
  дня симуляции; «сегодня» — по `Clock`. Случайность — `DemoRandom`, побитовая копия `kotlin.random.Random`
  (`XorWowRandom` и `nextInt`/`nextDouble`/`random`/`shuffled`): одно зерно, профиль и дата дают ту же организацию,
  что Kotlin. `tests/demo.rs` сверяет SQL-пробами (справочники, клиенты, контакты, расписание, журналы, абонементы,
  продажи, книга, задачи, события) с эталоном `tests/fixtures/kotlin_demo.json`.
  Регистрация зерно берёт из случайных бит UUID v7 (в Kotlin — `Random.Default`). Признак `demo` в `/auth/me` —
  `read::profile`. Отличие от Kotlin: Kotlin-наполнение обходит декораторы аудита у кастомных полей и у отмены и
  проведения занятий (`DbCustomFieldDefinitions`, `sessions.listAll`), а агрегаты Rust пишут аудит сами — в журнале
  демо-организации есть записи `custom_field` и `session`; данные те же.
- **nginx** — см. «nginx раздела 9» ниже.

Раздел 9, задача 13.2 — вход в кабинет клиента: HTTP-слой
[`crates/server/src/client_app_auth.rs`](crates/server/src/client_app_auth.rs) (все 11 маршрутов `ClientAppAuthApi`:
`auth/request-code`, `auth/request-call`, `auth/login`, `auth/mobile/login`, `auth/refresh`, `auth/mobile/refresh`,
`auth/logout`, `sessions`, `sessions/terminate`, `sessions/terminate-others`, `account/delete`), домен
`domain::clientapp::{codes, sign_in, sessions, billing}` (аналог `ClientAppCodes`, `ClientAppSignIn`,
`VerificationCodeDelivery`, `ClientAppSessions`, `VerificationBilling`), проекция `read::clientapp::sessions`,
адаптеры [`telegram_gateway.rs`](crates/server/src/telegram_gateway.rs) (Telegram Gateway, `TELEGRAM_GATEWAY_TOKEN`,
`TELEGRAM_GATEWAY_API_URL`, прокси `TELEGRAM_PROXIES` — общие с Bot API) и [`smsru.rs`](crates/server/src/smsru.rs)
(`callcheck`, `SMSRU_API_ID`, `SMSRU_API_URL`). Особенности:

- **Те же токены.** `Jwt::client_access_token` / `client_refresh_token` побайтно совпадают с `ClientAppJwtConfig`
  (`tests/auth.rs::rust_signed_client_tokens_equal_kotlin_tokens`), refresh токен Kotlin обновляется в Rust; cookie
  `client_app_access_token` (`Path=/api/client-app`, 15 минут) и `client_app_refresh_token`
  (`Path=/api/client-app/auth/refresh`, 60 дней) — запись Ktor. Нет/чужой/истёкший refresh — 401 `SESSION_REVOKED`.
- **Коды.** 6 цифр из `OsRng`, в базе — только `sha256(id + код)`; срок 5 минут, 5 попыток, повтор не раньше 60 с,
  не больше 5 в час и 10 в сутки на номер (коды и звонки — общий счёт), выпуск под `pg_advisory_xact_lock` номера,
  проверка — под `FOR UPDATE` строки (одновременные входы одним кодом: успешен один). Ответ на запрос кода одинаков
  для любого номера; доставка — фоном после ответа (`tokio::spawn`), исход (`SENT`, `NO_PAYER`, `UNDELIVERABLE`,
  `PROVIDER_ERROR`) пишется в строку кода. Звонок: статус у sms.ru — вне транзакции и не чаще раза в 2 с, вход и
  списание — под блокировкой строки проверки. Сроки кодов и сеансов — системное время, уведомление о долге —
  бизнес-часы. Код, токены и полный номер в журнал не пишутся (последние 4 цифры), кроме отладочной сборки:
  там вместо Telegram код пишется в журнал (`LoggingCodeSender`), как `LoggingVerificationCodeSender` в режиме
  разработки Kotlin.
- **Каналы доставки.** В Kotlin после удаления SMS канал один — Telegram Gateway; `Undeliverable` (у номера нет
  Telegram) записывается исходом `UNDELIVERABLE` без списания, перехода к следующему каналу нет — его нет и в Kotlin.
  Порт `VerificationCodeSender` оставлен, чтобы новый канал добавлялся без изменения `deliver`.
- **Оплата** — `Money`: цена канала `CLIENT_APP_TELEGRAM_COST` + `_MARKUP`, `CLIENT_APP_CALL_COST` + `_MARKUP`
  (рубли, точно до копейки, не меньше нуля — иначе сервер не стартует), списание `org_balance::charge` один раз на
  попытку (`charged_org_id`), уведомление владельцам `ClientAppLoginSuspended` при переходе порога долга. Аудита у
  этих операций нет — как в Kotlin. Версия условий — `2026-11-26`, как `clientApp.termsVersion` (без переменной).
  Release-сборка без `SMSRU_API_ID` не стартует — как `Di.kt`.
- **Отличие от Kotlin:** сетевой сбой sms.ru — причина `UNAVAILABLE` без имени Java-исключения
  (`UNAVAILABLE ConnectException` у Kotlin, таймаут соединения — тоже `UNAVAILABLE`, таймаут ответа — `TIMEOUT`);
  причина пишется только в `failure_reason` строки попытки.
- **Остановка процесса:** фоновая доставка кода — `tokio::spawn` вне запроса; при остановке сервера незавершённая
  доставка обрывается и строка кода остаётся `PENDING` без списания — как отмена `backgroundScope` в Kotlin.
- **nginx** — см. «nginx раздела 9» ниже.

**nginx раздела 9.** Раздел переключён на Rust (задача 13.3). На хосте `app.${DOMAIN}` regex-`location`-ы
`^/api/auth/(login|branches)$` (зона `crm_login`, `burst=20`) и
`^/api/auth/(sign-up|forgot-password|reset-password|confirm-email)$` (зона `crm_auth`, `burst=10`) ведут на
`server` с прежними `limit_req` и `limit_req_status 429`; остальные пути `AuthApi` (`refresh-token`,
`switch-branch`, `logout`, `my-branches`, `sessions*`) и `ProfileApi` раздела 2 (`/api/auth/me*`, прежде четыре
точных `location`) — одна prefix-`location /api/auth/` без лимита (regex выбирается раньше prefix, поэтому лимиты
входа не теряются). На хосте `clients.${DOMAIN}` regex-`location`-ы `request-code|request-call` (зона
`client_app_auth`) и `(mobile/)?login` (зона `client_app_login`) ведут на Rust с прежними лимитами, а prefix
`location /api/client-app/` — весь остальной кабинет (раздел 7, `refresh`, `mobile/refresh`, `logout`, `sessions*`,
`account/delete`) — тоже на Rust; regex-`location` раздела 7 со списком путей стала не нужна. На Kotlin с хоста
кабинета не идёт ничего; `client_max_body_size 11m` остался на уровне server-блока. Все 17 путей `/api/auth/` и 25
путей `/api/client-app/` спеки есть в роутере Rust. В dev (`dev/nginx/dev.conf`, лимитов нет) — те же
`location /api/auth/` и `location /api/client-app/` (оба хоста кабинета: 443 и 8090) на `:8081`. Переменные раздела
(`JWT_SECRET`, `CRM_PUBLIC_URL`, `CABINET_PUBLIC_URL`, `DEMO_MODE`, `SMTP_*`, `TELEGRAM_GATEWAY_*`, `SMSRU_*`,
`CLIENT_APP_*`) `server` получает из якоря `&server-env`; `CRM_LOGIN_RATE` / `CRM_AUTH_RATE` — переменные nginx.
Письма сброса пароля и подтверждения почты Rust пишет в outbox `org_emails`, отправляет их воркер Kotlin до 14.4
(решение 20); коды входа в кабинет Rust доставляет сам (Telegram Gateway, звонок sms.ru).
С задачи 14.4 (решение 22 в `orchestrator-decisions.md`) хост `app.${DOMAIN}` отдаёт 404 на `/api/client-app/`, как
хост кабинета на API CRM: раньше общая `location /api/` пропускала туда запрос кода и звонка без лимита зоны
`client_app_auth` (платная доставка кодов). CRM-веб API кабинета не вызывает, мобильные кабинеты ходят на
`clients.${DOMAIN}`; e2e — `tests/cabinet.spec.ts`. В dev лимитов нет, и хост CRM по-прежнему проксирует всё `/api/`.
Найдено при переключении: ответ об ошибке Rust (`AppError` → `ErrorResponse`) не содержал `"fields": null`, а Kotlin
(`encodeDefaults = true`) пишет его всегда, и zod-контракты веб-клиентов требуют поле. Кабинет не узнавал
`CLIENT_APP_TERMS_REQUIRED` и не показывал шаг условий (e2e UI `cabinet.spec.ts`), CRM получала пустой код ошибки во
всех переключённых раньше разделах. `error_response` в `core/src/errors.rs` пишет поле; тесты формата ошибок сверяют
тело целиком.

## Воркеры

Задача 14.1a — [`crates/server/src/workers/`](crates/server/src/workers/mod.rs): `Workers` (в `AppState`) держит шину
доменных событий, отправку писем и реестр периодических задач. С задачи 14.4 Rust — единственный сервер: `serve`
вызывает `state.workers.start(!config.test_hooks_enabled())` и держит возвращённый `JoinSet` до выхода (его сброс
останавливает циклы); тестовые хуки `/api/test/jobs/run` и `/api/test/drain` стенд e2e получает через общий
`location /api/`. Переменные `SMTP_*` сервис `server` получает из `deploy/docker-compose.prod.yaml`.

- **Исполнитель** — `spawn_loop`: шаг, затем пауза; шаг, выбравший полную пачку, повторяется без паузы. Ошибка и
  паника шага пишутся в лог и не останавливают цикл — единственная граница, где ошибка не всплывает (как широкий
  `catch` верхнего цикла Kotlin). Периодическая задача — `Job { name, interval, run }`; по таймеру они идут только
  без тестовых хуков, на стенде их запускает `jobs/run` с тем же `name`.
- **События** — `workers::events::EventBus` (`DomainEventBus` + `DomainEventWorker`): пачка по 10 из
  `domain_events` (`domain::events::outbox::due`, `FOR UPDATE SKIP LOCKED`, порядок создания), обработчики по
  `event_type`, `payload` разбирается в `DomainEvent` по `type` (лишние ключи игнорируются, как `ignoreUnknownKeys`);
  нет обработчиков — предупреждение и отметка обработанным. Ошибка — повтор через 10 с · 2ⁿ (не больше часа), на
  12-й — `failed_at`; `outbox::retry_failed` — `FailedDomainEvents.retry` для `admin events retry-failed` (14.2).
  Подписчики Kotlin — только `DebitReconciliation` (`SessionCompleted`, `AttendanceChanged`, `AttendanceMarked`);
  в Rust — `workers::memberships::subscribe` (14.1c, ниже).
- **Почта** — `workers::mail::EmailDispatcher` поверх трейта `domain::mail::Mailbox` обслуживает `org_emails`,
  включая системные письма. Диспетчер захватывает письма через `FOR UPDATE SKIP LOCKED` под свободные слоты
  (до четырёх на экземпляр), фиксирует токен аренды на 10 минут и вызывает SMTP вне транзакции. Только действующий
  токен позволяет записать результат. По истечении аренды другой воркер может захватить письмо. Ошибка даёт
  повтор через минуту, пятая зафиксированная ошибка переводит письмо в `FAILED`. Операция
  `domain::mail::outbox::retry_failed` возвращает письмо своей организации из `FAILED` в `PENDING` с прежним
  id, адресами и содержимым, сбрасывает ошибку и даёт пять новых попыток, начиная сразу. `SENT` сохраняется.
  Этот статус означает зафиксированный приём письма SMTP-сервером. Доставка во входящие и прочтение остаются
  неизвестными. Если сервер принял письмо перед сбоем записи `SENT`, повтор может отправить вторую копию.
  `Message-ID` строится из id письма и сохраняется при повторе. Получатель может принять обе копии даже с
  одинаковым заголовком. SMTP —
  [`smtp.rs`](crates/server/src/smtp.rs) на lettre: порт 587, вход по логину, STARTTLS, если сервер его предлагает
  (как `starttls.enable` без `required` у Jakarta Mail), `multipart/alternative`, соединение на письмо; корни
  сертификатов — системные (`rustls-platform-verifier`, в образе distroless — `/etc/ssl/certs`). Настройки, как в
  Kotlin, проверяются при отправке: негодный `SMTP_HOST` или `SMTP_FROM_ADDRESS` — ошибка письма, а не запуска.
- **Сообщения в каналы** (14.1b) — `workers::messages::MessageDispatcher` (`MessageDispatcher` и транспорты
  `ProviderChannelTransports`): раз в 5 с до 20 доставок `PENDING` по включённым интеграциям (`domain::deliveries::
  pending`), каждая в своей транзакции захватывается `FOR UPDATE SKIP LOCKED` вместе с конфигом канала (`claim`),
  отправляется и переводится (`PendingDelivery::next`, `settle`, момент `sent_at` — `Clock`): Telegram — `sendMessage`
  (429 и 5xx, недоступность — повтор, 403 — `BOT_BLOCKED`, 400 «chat not found» — `CHAT_NOT_FOUND`), SMS Aero — `sms/
  send` (отказы окончательные с кодами `SMS_AERO_*`, недоступность — повтор, таймаут после отправки — окончательный
  `SMS_AERO_NO_RESPONSE`, чтобы не слать платный дубль), SMSC и Twilio — заглушки `stub-…`. Повтор — до 5 попыток.
  Подключает `Workers::with_messaging` (в `AppState` уже вызван): цикл в `start`, шаг в `drain`.
- **Опрос Telegram** (14.1b) — `workers::telegram` (`TelegramPollingSupervisor`, `TelegramPoller`,
  `TelegramPollState`, `InboundEvent`): сверка раз в 10 с запускает опрос каждой включённой Telegram-интеграции и
  останавливает отключённые, удалённые, со сменой токена и упавшие (опросы живут в `JoinSet` супервизора). Опрос
  снимает вебхук (`deleteWebhook` без сброса накопленного: `getUpdates` при вебхуке отвечает 409), берёт аренду на
  60 с в `telegram_poll_state` (владелец — id экземпляра; при смене бота offset сбрасывается), `getUpdates` (25 с, до
  50, только `message`) вне транзакции, затем в одной транзакции проверяет аренду, пишет чаты, входящие и связки от
  имени системы организации интеграции и сдвигает offset; ответы бота — после коммита. Неудача (аренда чужая, Bot API
  недоступен или ошибка, откат) — пауза 5 с. `/start` — приветствие с кнопкой контакта, свой контакт — автопривязка
  по номеру (`LINKED`/`PHONE_RECEIVED`), чужой — повторная просьба, текст и вложения (`[вложение: …]` с подписью) —
  входящие; пустые имя и подпись — по пробелам Kotlin `isBlank` (`is_kotlin_whitespace`). Упавший опрос (паника задачи)
  сверка запускает заново (тест `supervisor_restarts_crashed_poller`). Аренда и offset — `now()` базы, как в Kotlin (модуль в `server/`, не под `check-clock`). В `drain` не
  входит, как и в Kotlin. Утечек между организациями нет: всё пишется в организацию интеграции (тест
  `inbound_stays_in_integration_org`). Отличия 14.1b от Kotlin: конфиг канала читается в `claim` тем же запросом, а не
  отдельным `senderById`, поэтому ветки `CHANNEL_NOT_FOUND` нет (интеграцию с доставками не удалить — внешний ключ);
  `NoResponse` SMS Aero — только таймаут после установки соединения, таймаут соединения — недоступность (повтор);
  у воркеров свой экземпляр `TelegramBotApi` (индекс удачного прокси не общий с проверкой настроек).
- **Бизнес-процессы** — исполнитель выбирает готовые запуски из `business_process_runs` независимо от результата
  доставки события другим подписчикам. Фоновый проход выполняет до четырёх коротких транзакций одновременно.
  В каждой обрабатывается один узел или исход отправки письма. `READY` с будущим `next_attempt_at` ждёт
  технического повтора. Временный локальный сбой даёт до 12 попыток с задержкой от 10 секунд до часа.
  `WAITING_EMAIL` ссылается на сохранённое письмо. Исполнитель продолжает после `SENT` или фиксирует отказ после
  `FAILED` в почтовой очереди. Запуск завершается в `SUCCEEDED` либо `FAILED`. У шага до результата есть
  состояния `PENDING` и `WAITING_EMAIL`, после результата — `SUCCEEDED` или `FAILED`. Ручной повтор возобновляет
  отказавший узел и сохраняет историю. Для письма используется прежний id.
  Захват запуска через `FOR UPDATE SKIP LOCKED`, локальный эффект, история и перенос указателя входят в одну
  транзакцию. PostgreSQL ограничивает запрос пятью секундами, транзакцию — 30 секундами. После обрыва
  блокировка освобождается, а новый проход читает сохранённый указатель.
  Ожидание SMTP переживает перезапуск, включая случай, когда результат отправки уже записан в почтовой очереди.
- **Хуки** — `POST /api/test/jobs/run` (`{"job": …}`, неизвестное имя — 400 `TEST_JOB_UNKNOWN`) и `POST
  /api/test/drain` (события, письма, сообщения в каналы и один шаг БП за круг). Успешный ответ означает, что
  последний круг был пустым. Если каждый из 200 кругов обработал работу, хук возвращает 400 `TEST_DRAIN_LIMIT`.
  Следующий вызов продолжит с сохранённого состояния. При будущем повторе или письме без окончательного
  исхода пустой круг завершает `drain`. Хуки находятся в
  [`test_hooks.rs`](crates/server/src/test_hooks.rs), токен и 404 — как у `clock`.
- **Время** готовности и повторов очередей и аренды писем берётся из PostgreSQL. Доменные действия и отображаемая
  история бизнес-процессов используют `Clock`.
- Отличия от Kotlin: `last_error` события и письма хранит ошибку Rust с цепочкой причин (`{:#}`), у бизнес-ошибки —
  с кодом (`CODE: текст`), у Kotlin только текст; `payload` с `type`, не совпадающим с `event_type`, — явная ошибка
  (в Kotlin — ошибка приведения типа, итог тот же: повтор); паника шага ловится, как исключение. **Таймаут SMTP:** у
  Jakarta Mail таймаутов нет (зависший сервер останавливает воркер навсегда), у lettre — только на TCP-соединение
  (60 с), поэтому отправка письма целиком ограничена 2 минутами (меньше аренды). Остальное в письме как у Jakarta
  Mail: `From` с именем, тема в encoded-word UTF-8, `Date` и `Message-ID`, части text/html в UTF-8; кодирование
  частей (base64 или quoted-printable) lettre выбирает сам; `Reply-To` нет ни у одной реализации; сертификат
  STARTTLS проверяется с именем хоста, как `ssl.checkserveridentity` Angus Mail по умолчанию.
- **Абонементы, журналы, расписание** (14.1c) — `Workers::new` получает `Clock` (на стенде — `TestClock`), подписывает
  сверку списаний и регистрирует задачи с именами и интервалами Kotlin. Каждая единица работы — своя транзакция от
  имени системы (`SystemCtx`), «сегодня» — `domain::org::today_of` момента `clock.now()`; ошибка одной единицы в
  планировщике пишется в лог, в обработчике события — откатывает и повторяется шиной.
  - `workers::memberships` — `DebitReconciliation`: `domain::memberships::reconcile_debit` по текущему журналу
    (повтор события не дублирует списание), затем уведомление «к закрытию» при исчерпании ручного абонемента в срок
    и задача «Проверить клиента» при активации списанием. `MembershipScheduler` (`memberships`, 15 мин) выбирает
    абонементы через `read::memberships::due_memberships`, выполняет `Membership::advance_calendar` (активация
    «с даты» и по крайней дате, снятие истёкшей заморозки) и публикует `MembershipExpired`. Реакцию на истечение
    определяет БП организации. Уведомление об исчерпании
    записывается в историю как `CLOSE_NOTIFIED` с `recipientId`. Долги проверяет
    `read::memberships::unpaid_sessions` (принимает `Actor`).
  - `workers::journals` — `OverdueJournalScheduler` (`overdue-journals`, 5 мин): выборка
    `read::sessions::due_journal_sessions`, резервирование `domain::attendance_control::reserve_overdue_journal_task`,
    правило срока — `athletica_core::journal_window` (`JournalWindowSql`; значения по умолчанию — литералы).
  - `workers::schedules` — `syncAllSchedules` (`schedule-sync`, 24 ч): организации с группами,
    `domain::schedule_sync::sync` (теперь принимает организацию, а не сотрудника).
  - Выборки идут по всем организациям, каждая единица работы обрабатывается в контексте своей организации.
- Тесты: `domain::events::outbox`, `domain::mail::outbox` (SQL очередей), `server::workers` (исполнитель, `drain`,
  `jobs/run`), `server::workers::events` (каждый тип события в формате Kotlin — эталоны `domain/testdata/events`,
  повторы, `failed_at`), `server::workers::mail` (ящик-заглушка), `server::workers::messages` (строки Kotlin по
  эталону `outbound.json`, ответы Bot API и SMS Aero, исчерпание повторов, захваченная доставка, `drain` и `start`),
  `server::workers::telegram` (фейковый Bot API на localhost: offset, каждый вид обновления, откат, чужая аренда,
  сеть, позиция Kotlin в `telegram_poll_state`, супервизор), `server::smtp` (фейковый SMTP-сервер на
  localhost), `server::test_hooks`,
  `server::workers::memberships`, `server::workers::journals`, `server::workers::schedules` (сценарии Kotlin-тестов
  `DebitReconciliationTest`, `MembershipSchedulerTest`, `DebtRepaymentTest`, `OverdueJournalSchedulerTest`; события —
  эталоны Kotlin).

## Хранилище файлов

Граница — трейт `domain::storage::FileStorage` (бакет, загрузка, подписанная ссылка; аналог `MinioService`),
реализация — [`crates/server/src/storage.rs`](crates/server/src/storage.rs) (`S3Storage`), в `AppState` — как
`Arc<dyn FileStorage>`. Два клиента, как у Kotlin: внутренний (`STORAGE_ENDPOINT`) загружает, публичный
(`STORAGE_PUBLIC_ENDPOINT`) только подписывает ссылки — локально, без сети и без доверия к сертификату публичного
адреса. Ссылка — path-style, `X-Amz-Expires=3600`, порядок параметров как у MinIO Java. `serve` при старте
создаёт бакет, если его нет (`ensureBucketExists`). Метаданные — `domain::uploads` (`stored_upload` кладёт файл,
`StoredUpload::record` пишет строку `uploads`), чтение — `read::uploads::upload_by_id`; подпись ссылки — дело
реализации `XxxApi` (Uploads — [`crates/server/src/uploads.rs`](crates/server/src/uploads.rs)), ей же
подписываются аватары и логотипы раздела 2.

**Выбор `object_store` (0.14, фича `aws`), а не `rust-s3`** (design.md, Open Questions) — по пробе на RustFS
из `dev/` compose: обе библиотеки загружают объект с `Content-Type` и `Content-Disposition` (RustFS отдаёт их по
ссылке), подписывают ссылку на недоступный публичный адрес без сети и дают URL того же вида, что MinIO Java;
по числу зависимостей (~170) и чистой сборке (~11 с) они равны. Решили:

- `object_store` — проект Apache Arrow с активной поддержкой; `rust-s3` 0.39 держится за reqwest 0.12, тогда
  как разделам с HTTP-клиентами (D4) нужен актуальный reqwest 0.13 — с `rust-s3` их было бы два, плюс
  `attohttpc` и `sysinfo` в дереве;
- `object_store` берёт ключ как есть (`Path::parse`), без перекодирования сегментов, — ключ в хранилище совпадает
  с `uploads.object_key`, по которому ссылку подписывает и Kotlin; негодный ключ (`.`/`..`) — 500, а не другой объект;
- создания бакета в `object_store` нет — `ensure_bucket` шлёт подписанные им же `HEAD`/`PUT` на корень бакета
  (`HeadBucket`/`CreateBucket`), проверено на RustFS;
- TLS reqwest — rustls с aws-lc-rs (провайдер ring в rustls 0.23.48 устарел: без постквантовых алгоритмов);
  aws-lc-sys собирается одним C-компилятором, cmake не нужен (собрано на машине без cmake).

Отличия от Kotlin: лимит тела загрузки 50 МиБ (`formFieldLimit` Ktor по умолчанию) Rust применяет ко всему телу,
Kotlin — к каждой части формы; превышение в обоих — 400 `INVALID_REQUEST`, а nginx всё равно режет тело на 11 МБ.
`downloadObject` — `FileStorage::get_object` (импорт клиентов, вложения ассистента); `deleteObject` —
`FileStorage::delete_object` (ассистент удаляет вложения, строки которых уже прочитаны).

## Запуск

```bash
cargo run --bin athletica -- serve   # из server/; переменные окружения — как у Kotlin (application.conf)
```

Сервер читает те же переменные, что `application.conf`: `PORT`, `POSTGRES_URL` (JDBC-адрес
`jdbc:postgresql://…`), `POSTGRES_USER`, `POSTGRES_PASSWORD`, `JWT_SECRET`, `E2E_TEST_HOOKS_TOKEN`, хранилище файлов `STORAGE_ENDPOINT`,
`STORAGE_PUBLIC_ENDPOINT`, `STORAGE_ACCESS_KEY`, `STORAGE_SECRET_KEY`, `STORAGE_BUCKET`, ЮKassa `YOOKASSA_SHOP_ID`,
`YOOKASSA_SECRET_KEY`, `YOOKASSA_RETURN_URL`, `YOOKASSA_API_URL`, проверка каналов связи `TELEGRAM_PROXIES`,
`TELEGRAM_BOT_API_URL`, `SMSAERO_API_URL`, кабинет клиента `CABINET_PUBLIC_URL`, `CLIENT_APP_DEBT_THRESHOLD`,
`CLIENT_APP_TELEGRAM_COST`, `CLIENT_APP_TELEGRAM_MARKUP`, `CLIENT_APP_CALL_COST`, `CLIENT_APP_CALL_MARKUP`, вход в
кабинет `TELEGRAM_GATEWAY_TOKEN`, `TELEGRAM_GATEWAY_API_URL`, `SMSRU_API_ID`, `SMSRU_API_URL` — пока только их; переменные
остальных подсистем добавляются вместе с разделами. Уровень журнала — `RUST_LOG` (по умолчанию `info`).
Перед стартом `serve` применяет миграции и запускает воркеры — см. «Схема базы» и «Воркеры». Отладочная сборка — режим разработки
(`JWT_SECRET` по умолчанию допустим), release-сборка без надёжного `JWT_SECRET` и с ключами хранилища по умолчанию не стартует, как Kotlin без
`-Dio.ktor.development=true`. С `E2E_TEST_HOOKS_TOKEN` часы тестовые и есть `POST /api/test/clock`.

В dev — `mise run server` из корня (порт 8081; dev-nginx отправляет на него всё `/api/`, `dev/nginx/dev.conf`),
образ — `Dockerfile` (distroless, пользователь `nonroot`). Dev-базу, которую мигрировал Liquibase, `serve` не примет
(нет журнала `_sqlx_migrations`) — её пересоздать или пометить, как в `deploy/DEPLOY.md`, раздел 9. Мобильные кабинеты
в dev ходят через dev-nginx на порт 8090 (`cabinet/android/README.md`, `cabinet/ios/README.md`).

## CLI

`athletica` — те же подкоманды, справка, вывод и коды возврата, что у Kotlin CLI (`docs/cli.md`, спека `admin-cli`,
design.md, D15): `serve`, `admin org find|credit|debit|seed`, `admin user reset-password`,
`admin events retry-failed`. Код — [`crates/server/src/cli/`](crates/server/src/cli/) (clap derive), корень —
`main.rs`. Команды `admin` поднимают только пул базы из `POSTGRES_URL`, `POSTGRES_USER`, `POSTGRES_PASSWORD`
(обязательны, без значений по умолчанию, как `AdminDi.fromEnv`) — без HTTP-порта, хранилища, миграций и воркеров;
справка и ошибки разбора базу не открывают. Вызов группы без подкоманды (`athletica`, `athletica admin`) — её
справка в stdout и код 0, ошибка разбора — stderr и код 1, подкоманды `help` нет (как clikt; clap по умолчанию
даёт код 2, справку без подкоманды пишет в stderr и добавляет `help`). Корректировка баланса — `domain::org_balance::adjust` (`admin_credit`/`admin_debit`,
без аудита, как в Kotlin), наполнение — `server::demo` на системных часах, перезапуск событий —
`domain::events::outbox::retry_failed`. Пароль `reset-password` — `rpassword` с терминала; без терминала —
строкой из stdin, подсказка в stderr. Тесты запускают бинарник над базой теста (`tests/cli.rs`).

```bash
mise run admin org find ЦР        # из корня; нужны POSTGRES_URL, POSTGRES_USER, POSTGRES_PASSWORD
mise run admin -- --help
cargo run -q --bin athletica -- admin events retry-failed   # из server/
```

Отличия от Kotlin: тексты справки и ошибок разбора — clap (`error: unrecognized subcommand`,
`the following required arguments were not provided`, `unexpected argument`) вместо clikt; сумма
`credit`/`debit` — точное десятичное `Decimal` вместо `Double` (округление до копеек — половина вверх, как
`roundToLong`, но `1.005` — `1,01 ₽`, у `Double` — `1,00 ₽`); без терминала подсказки пароля идут в stderr (у
mordant — в stdout); недоступная база — ошибка команды с кодом 1 до первого запроса (у Kotlin пул ленивый: `find`
печатает «Ошибка при поиске» по каждому запросу и выходит с 0).

## DB-тесты

DB-тесты берут Postgres по `TEST_DATABASE_URL` (пользователь с правом `CREATEDB`): локально — из `dev/` compose,
в CI — service-контейнер job'а `.github/workflows/server.yml`:

```bash
export TEST_DATABASE_URL=postgres://athletica:secret@localhost:5433/postgres   # dev/ compose
```

Тесты хранилища (`server::uploads`) берут RustFS по `TEST_STORAGE_URL` — адрес S3 API с ключами, бакет
`athletica-rs-test` создаётся сам, файлы разработчика в `athletica-crm` не трогаются. Локально — RustFS из `dev/`
compose (его root-ключи — `STORAGE_ACCESS_KEY`/`STORAGE_SECRET_KEY` из `mise.local.toml`), в CI — service-контейнер
`rustfs` того же job'а. Без переменной эти тесты пропускаются с сообщением в выводе (локальный `mise run check`
без RustFS остаётся зелёным); подпись ссылки и разбор формы проверяются и без неё:

```bash
export TEST_STORAGE_URL="http://$STORAGE_ACCESS_KEY:$STORAGE_SECRET_KEY@127.0.0.1:9000"   # dev/ compose
```

Фикстура — `athletica_core::testing` (фича `test-support`, подключается в `[dev-dependencies]`):
`TestDb::new().await?` даёт свою базу на тест (`db.pool`), созданную `CREATE DATABASE … TEMPLATE` из шаблона
`athletica_tpl_<хеш миграций>`, и удаляет её при drop. Шаблон наполняется миграциями `server/migrations`
(`athletica_core::schema::MIGRATOR`, тот же путь, что у `serve`) и создаётся один раз на набор миграций под
advisory lock; изменение миграций даёт новый шаблон, старые можно удалить руками.
`employee_ctx(org_id)` — контекст сотрудника для тестов, аналог Kotlin `employeeContext()`.

Даты и время jiff в sqlx — обёртки крейта `jiff-sqlx` (`timestamptz`, `timestamp`, `date`, `time`, `interval`):
привязка `.bind(now.to_sqlx())` (трейт `jiff_sqlx::ToSqlx`), чтение — поле или `query_scalar` типа
`jiff_sqlx::Timestamp` и `.to_jiff()`. Строки с `::timestamptz` не нужны.

Токены и хеш пароля, выданные Kotlin, — `crates/server/tests/fixtures/kotlin_auth.json` (см. «Эталоны Kotlin»).

## Эталоны Kotlin

`crates/*/tests/fixtures/kotlin_*.json` и `kotlin_assistant_xlsx/` (а также эталоны в `crates/domain/testdata/`) сняты
с Kotlin-сервера Kotlin-генераторами при переносе. Генераторы удалены вместе с Kotlin (задача 14.5), поэтому эталоны
заморожены: это данные тестов, они не перегенерируются. Изменение поведения, которое расходится с эталоном, —
осознанная правка эталона и теста вместе.

## Схема базы

Схема — миграции sqlx в `migrations/`, встроенные в бинарник (`athletica_core::schema::MIGRATOR`). Первая —
`0001_baseline.sql`: последняя схема Liquibase Kotlin-сервера, снятая `pg_dump --schema-only` без служебных таблиц
Liquibase, владельцев и грантов (design.md, D12; задача 14.3). Baseline заморожен: развёрнутые базы записали его
контрольную сумму в `_sqlx_migrations`, и изменённый файл `serve` отвергнет. Новое изменение схемы — следующий файл
`migrations/NNNN_*.sql` (например, `0002_org_id_indexes.sql`). Индексы, ограничения и триггеры baseline — в порядке
создания (OID), а не имён: от него зависит, какой из уникальных индексов таблицы первым сообщит о нарушении, —
например, `employees_pkey` раньше `employees_id_org_unique`, иначе `on_violation("employees_pkey")` не сработает.

`serve` применяет миграции (`MIGRATOR.run`) при каждом старте (с задачи 14.4, когда Kotlin-сервис убран из
развёртывания): журналы миграций Liquibase (`databasechangelog`) и sqlx (`_sqlx_migrations`) друг о друге не знают,
поэтому базу, мигрированную Liquibase, перед первым стартом пересоздают или помечают (`deploy/DEPLOY.md`, раздел 9).

## Скорость сборки

Настройки (design.md, D3) — `.cargo/config.toml`: `debug = "line-tables-only"`, зависимости в dev с
`opt-level = 1`. Линкер не переопределён: на macOS системный ld (ld-prime) не уступает lld, на x86_64 Linux
rustc с 1.90 сам линкует через rust-lld; mold подключается локально `RUSTFLAGS="-C link-arg=-fuse-ld=mold"`.

Замеры: Apple M4 (10 ядер), Rust 1.100.0, `cargo nextest` 0.9.152, тёплый кэш реестра.

| Сборка | Скелет | Заглушка раздела | Заглушка раздела без `.cargo/config.toml` |
|---|---|---|---|
| чистая (`cargo build`) | 0,6 с | 46 с | 14 с |
| первая сборка тестов + прогон | — | 2,8 с | 2,6 с |
| правка в `domain` → `cargo nextest run` | — | 1,2–1,3 с | 1,1–1,2 с |
| правка в `core` → `cargo nextest run` | — | 2,6 с | 2,4 с |

«Заглушка раздела» — скелет с зависимостями из D4, которые понадобятся первым (tokio, axum, tower-http, sqlx
с postgres/rustls/uuid/rust_decimal, serde, jiff, uuid, tracing, thiserror), функцией и `FromRow`-структурой
в `domain`, unit-тестом и роутером axum в `main`; в репозиторий не входит. Цель D3 — инкрементальная
пересборка с тестом ≤ 10 с — выполнена с запасом.

`opt-level = 1` для зависимостей утраивает чистую сборку и не ускоряет инкрементальную: он нужен ради
скорости самих тестов (argon2, разбор JSON, sqlx), а чистая сборка в CI закрыта кэшем `Swatinem/rust-cache`.
Пересмотреть, если после группы 3 тесты без него не медленнее.

После каждого переведённого раздела сюда добавляется строка: время инкрементальной пересборки с тестами
после правки в домене раздела.

| Раздел | правка в `domain` → `cargo nextest run` (все крейты) | → `cargo nextest run -p domain` |
|---|---|---|
| 1. Справочники (139 тестов, из них 14 в `domain`) | 4,8–5,9 с | 2,2–3,7 с |
| 2. Организация и сотрудники (180 тестов, из них 34 в `domain`) | 7,8–9,3 с | 2,2–2,5 с |
| 3. Клиенты (257 тестов, из них 61 в `domain`) | 8,4–10,1 с | 3,1–3,8 с |
| 5. Финансы (518 тестов, из них 226 в `domain`) | 30,0–48,4 с | 10,0–13,9 с |

Замер раздела 1 — правка `crates/domain/src/halls.rs`, три прогона, машина под нагрузкой соседних сборок
(load average ~15); время включает прогон тестов (≈1–2 с всех, 0,9 с `domain`).
Замер раздела 2 — правка `crates/domain/src/employees.rs`, три прогона, load average ~5; прогон тестов —
≈2,2–4,5 с всех и 1,1 с `domain`.
Замер раздела 3 — правка `crates/domain/src/clients.rs`, три прогона, load average ~35 (соседние сборки); прогон
тестов — ≈3,9–5,7 с всех и 1,5–2,2 с `domain`.
Замер раздела 5 — правка `crates/domain/src/memberships/mod.rs`, три прогона во время полного прогона e2e
(load average ~25–45); прогон тестов — ≈23–42 с всех и 8–10 с `domain`, так что сама пересборка — 6–9 с и 2–4 с.
Первый прогон `-p domain` (42 с) не в счёт: он пересобирал тестовый бинарник под набор фич одного крейта.
Раздел 4 замер не добавлял.
