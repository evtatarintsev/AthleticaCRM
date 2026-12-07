# Tasks

Общее правило для групп 5–13 (перевод разделов 1–9): домен и проекции переносятся с DB-тестами на
фикстуре базы из шаблона (D9), локализуемые тексты раздела — в `i18n`, реализации `XxxApi` — в `server`;
раздел считается переведённым, когда `mise run check-rs` зелёный, `mise run e2e` проходит на смешанном
стенде с разделом на Rust без обновления снимков, а `location`-ы раздела в
`deploy/nginx/prod.conf.template` (его же берёт стенд e2e) и `dev/nginx/dev.conf` указывают на Rust. Время инкрементальной пересборки
после правки в домене раздела записывается в `server-rs/README.md`.

## 1. Скелет: workspace, инструменты, сборка

- [x] 1.1 Создать `server-rs/` (cargo workspace: `core`, `i18n`, `api`, `domain`, `read`, `server`) с `rust-toolchain.toml` и `.cargo/config.toml` (линкер, `debug = "line-tables-only"`, `opt-level = 1` для зависимостей); проверка: `cargo build` проходит, граф зависимостей крейтов совпадает с таблицей D2 (`cargo tree --depth 1 -p read` не содержит `domain`)
- [x] 1.2 Добавить Rust в `mise.toml` и задачи `check-rs` (fmt, clippy `-D warnings` + `unwrap_used`/`expect_used`, `missing_docs`, nextest) и `check-clock-rs` по правилам D8; проверка: `mise run check-rs` и `mise run check-clock-rs` зелёные, намеренный `Timestamp::now()` в `domain` роняет `check-clock-rs`
- [ ] 1.3 CI-job для `server-rs` (кэш cargo, service-контейнер Postgres с `TEST_DATABASE_URL`, `mise run check-rs`, `check-clock-rs`); проверка: job зелёный в PR
- [x] 1.4 Замерить чистую и инкрементальную сборку на заглушке раздела и записать в `server-rs/README.md` вместе с описанием крейтов и команд; проверка: инкрементальная пересборка с тестом ≤ 10 с

## 2. Эмиттер `axum`

- [x] 2.1 Создать `typespec/bindings/rust.tsp` с привязками всех скаляров `kotlin.tsp` к типам `core`; проверка: каждый скаляр из `kotlin.tsp` имеет привязку (golden-тест на полный список)
- [x] 2.2 Реализовать `typespec/emitters/axum`: модели serde, объединения, `Option` для необязательных полей; проверка: golden-тесты в `mise run typespec-test`, сгенерированные модели компилируются
- [x] 2.3 Генерировать трейты `XxxApi` и `xxx_routes()` с разбором тела/query, контекстом по схеме аутентификации, multipart и файловыми ответами как в ktor-эмиттере; проверка: golden-тесты, `cargo build -p api`
- [x] 2.4 Подключить эмиттер к `mise run generate` (вывод в `server-rs/crates/api/src/generated/`) и к CI-job `contracts`; проверка: `mise run generate` без изменений в дереве после коммита, job `contracts` падает на рассинхроне
- [x] 2.5 Обновить `typespec/README.md` (эмиттер axum и привязки); проверка: описанные команды выполняются как написано

## 3. Ядро: `core`, `i18n`, ошибки, хранилище, аутентификация

- [x] 3.1 `core`: ID-типы, умные конструкторы (`TryFrom` + serde `try_from`), `Money` с `from_db`/`to_db`/`formatted`, `Lang`, права; проверка: unit-тесты на инварианты, арифметику и форматирование `Money` с теми же примерами, что Kotlin-тесты
- [x] 3.2 `AppError` с `IntoResponse`, макросы `ensure!`/`ensure_some!`, перевод ошибок sqlx (`on_violation`, SQLSTATE 22 → `InvalidValue`), отказы экстракторов axum → 400 `INVALID_REQUEST`, fallback → 404 `NOT_FOUND`, 401 с текстовым телом как в Kotlin, `CatchPanic` → 500; проверка: тесты статусов и тел для каждого варианта, включая битый JSON, неверный тип поля и неизвестный путь
- [x] 3.3 `Clock`, `SystemClock`, `TestClock` (только вперёд, `TEST_CLOCK_BACKWARDS`); проверка: unit-тесты установки и попытки вернуть время назад
- [x] 3.4 `i18n`: каркас `Text`, шаблоны, `plural` ru/en, форматирование дат; разбор `Accept-Language` в `server`; проверка: тесты форм множественного числа и разбора заголовка на тех же примерах, что в Kotlin
- [x] 3.5 Фикстура тестовой базы (D9): шаблон `athletica_tpl_<хеш>` из Liquibase-файлов в порядке `includeAll` (файл — один `raw_sql`) под advisory lock, база на тест через `CREATE DATABASE … TEMPLATE`; проверка: тест сравнивает `pg_dump --schema-only` шаблона и базы после Liquibase — совпадают; параллельный `cargo nextest run` создаёт шаблон один раз
- [x] 3.6 `AppState`, пул sqlx, конфигурация из тех же переменных окружения, что `application.conf` (без Sentry), tracing; проверка: `athletica serve` стартует на стенде, не трогая историю миграций
- [x] 3.7 Проверка JWT сотрудника и кабинета (сотрудник — `Authorization`, затем cookie; кабинет — cookie, затем `Authorization`), загрузка сотрудника, отзыв и блокировка по таблице сессий, контексты `EmployeeCtx`/`ClientProfileCtx`/`ClientAccountCtx`, argon2 PHC; проверка: тест принимает токен и хеш, выданные Kotlin-кодом (фикстура), в заголовке и в cookie, и отклоняет отозванную сессию с 401
- [x] 3.8 Тестовый хук `/api/test/clock` (тот же контракт и заголовок); проверка: DB-тест/HTTP-тест установки и отказа без токена (404)

## 4. Деплой и стенд сосуществования

- [x] 4.1 Dockerfile `server-rs` (multi-stage, минимальный runtime-образ с корневыми сертификатами и базой часовых поясов), сервис в `deploy/docker-compose.prod.yaml` с теми же переменными окружения и `depends_on` на здоровый Kotlin-сервис (владелец схемы), сборка и публикация образа в `.github/workflows/docker.yml`; проверка: образ собирается, контейнер стартует в compose после миграций Kotlin, исходящий HTTPS-запрос и «сегодня» в поясе организации работают в контейнере
- [x] 4.2 Оверлей стенда e2e: Rust-сервис, `/api/test/rs/clock`; `setDate` в `e2e/support` ставит время обеим реализациям и падает, если любая установка отклонена; `npm run check` в `e2e/`; проверка: `mise run e2e` зелёный, nginx на Rust пока ничего не отправляет
- [x] 4.3 Снять в Kotlin `Di.kt` обёртки `LocMemCachedOrganizations` и `LocMemCachedOrgBalances` (D18); проверка: `./gradlew build`, DB-тест — пояс организации, изменённый прямым SQL, виден следующему запросу
- [x] 4.4 Локальная разработка на двух серверах: порт Rust, `mise run server-rs`, маршрутизация переведённых разделов в `dev/nginx/dev.conf` (прокси Vite идёт через dev-nginx или повторяет те же пути); проверка: `mise run all` с двумя серверами открывает CRM и кабинет, запрос к заглушке раздела доходит до Rust
- [x] 4.5 Описать схему сосуществования, откат раздела и порядок в `deploy/DEPLOY.md` и раздел про `server-rs` в `CLAUDE.md` (Mandatory Checks: `mise run check-rs`, `check-clock-rs`); проверка: описанные команды выполняются как написано

## 5. Раздел 1 — справочники

- [x] 5.1 Перевести Branches, Halls, Disciplines, SportCatalog, LeadSources, AttendanceLabels, CustomFields (домен, проекции, тексты, реализации `XxxApi`) с DB-тестами; проверка: `mise run check-rs`
- [x] 5.2 Переключить раздел в прод-шаблоне nginx и `dev/nginx/dev.conf`; проверка: `mise run e2e` на смешанном стенде без обновления снимков; замер пересборки в README
- [x] 5.3 Зафиксировать в `server-rs/README.md` шаблоны раздела (проекция, агрегат, реализация `XxxApi`, DB-тест), по которым переводятся следующие; проверка: шаблоны ссылаются на реальные файлы раздела 1

## 6. Раздел 2 — организация и сотрудники

- [x] 6.1 Хранилище файлов (трейт + `object_store`/`rust-s3` по пробе с S3-хранилищем: загрузка, presigned URL, публичный endpoint) и Uploads; проверка: DB/интеграционный тест на rustfs из dev compose
- [x] 6.2 Перевести Org, Employees, Roles, Profile, UserDisplaySettings, Audit с DB-тестами и тестом формата payload поставленных доменных событий; проверка: `mise run check-rs`, хеш пароля, записанный Rust (смена пароля, создание сотрудника), принимает Kotlin `PasswordHasher` (фикстура)
- [x] 6.3 Переключить раздел — пути `ProfileApi` под `/api/auth` точными `location`-ами, остальной `/api/auth` остаётся на Kotlin; проверка: вход через Kotlin с паролем, изменённым через Rust, и `mise run e2e` (включая загрузку файлов) на смешанном стенде

## 7. Раздел 3 — клиенты

- [x] 7.1 Перевести Clients, ClientNotes, медсправки с DB-тестами проекций списка (фильтры, сортировка, пагинация, кастомные поля) и тестами формата событий; проверка: `mise run check-rs`
- [x] 7.2 Перевести ClientImport (csv, calamine) с тестами разбора строк и ошибок строки; проверка: тесты на файлах-примерах из Kotlin-тестов
- [x] 7.3 Переключить раздел; проверка: `mise run e2e` на смешанном стенде

## 8. Раздел 4 — группы и расписание

- [x] 8.1 Перевести Groups, Schedule, Sessions, Attendance, Home с DB-тестами, включая «сегодня» в поясе организации через `Clock`; проверка: `mise run check-rs`
  - Прогресс: часть a — Groups (все маршруты `GroupsApi`, агрегат и расписание группы, сверка занятий `domain::schedule_sync`, уведомление о смене расписания, проекции `read::groups`) переведена с DB-тестами; часть b — Sessions, Schedule, Home (все маршруты `SessionsApi`, `ScheduleApi`, `HomeApi`; агрегат `domain::sessions` — разовое занятие, отмена, перенос, тренеры занятия с аудитом; событие `SessionCancelled` в outbox `domain::events` с тестом формата; проекции `read::sessions`, `read::schedule`, `read::home`, общий SQL `read::session_sql`) переведена с DB-тестами, e2e-сценарий S12 (path против query) прогнан на стенде; часть c — Attendance (все маршруты `AttendanceApi`; журнал `domain::attendance`, проведение `Session::complete`; события `SessionCompleted`, `AttendanceMarked`, `AttendanceChanged` с эталонами payload, которые разбирает `DomainEventBus` Kotlin; списания остаются за обработчиком Kotlin; проекции `read::attendance`, включая предпросмотр списаний) переведена с DB-тестами.
- [x] 8.2 Перевести ScheduleWidgets и PublicSchedule; проверка: DB-тесты и сценарии публичного виджета в e2e
- [x] 8.3 Переключить раздел; проверка: `mise run e2e` на смешанном стенде, в том числе сценарии `e2e/scenarios/time`

## 9. Раздел 5 — финансы

- [x] 9.1 Перевести главную книгу и шаблоны проводок, Sales, Memberships, Tariffs с DB-тестами по `docs/ledger.md`; проверка: `mise run check-rs`, тесты проводок на тех же примерах, что Kotlin
  - Правило подбора абонемента (`MembershipCandidateSql`) свести в одно место с его временной копией в предпросмотре списаний `read::attendance::debit_preview` (8.1, часть c).
  - Прогресс: часть a — главная книга (`domain::ledger`: счета, блокировки, остатки, запись и сторно; все шаблоны проводок `docs/ledger.md` в `ledger::entries` с тестами на примерах Kotlin `LedgerEntryTest`, `LedgerTest`, `FinanceTest`), корректировка аванса `domain::client_payments::adjust` (импорт клиентов переведён на неё) и Tariffs (все маршруты `TariffsApi`, агрегат `domain::tariffs` с аудитом, проекция `read::tariffs`) переведены с DB-тестами; часть b — Memberships (все маршруты `MembershipsApi`, агрегат `domain::memberships` с аудитом и доменной сверкой списаний, проекции `read::memberships`, продажа выдачи `domain::sales::create` и оплата `domain::client_payments::pay`) переведена с DB-тестами на примерах `DbMembershipsTest`, `MembershipRulesTest`, `DebitCandidateScenariosTest`, `DebitReconciliationTest`, `DebtRepaymentTest`, `MembershipExtensionTest`, `MembershipFreezeTest`; правило подбора абонемента сведено в `athletica_core::subscription`, копия в `debit_preview` убрана. Воркер `DebitReconciliation`, `MembershipScheduler`, уведомление «к закрытию» и задача «Проверить клиента» — с разделом 14. Часть c — Sales целиком (все маршруты `SalesApi`, возврат и отмена продажи в `domain::sales`, проекция `read::sales::detail`), `ClientPayments` целиком (`payout`, `reverse`) и `CashOperations` (`domain::cash_operations`: приход, расход, перевод, сторно) переведены с DB-тестами на примерах `FinanceTest`; маршруты `FinanceApi` и проекции финансов — 9.2.
- [x] 9.2 Перевести Finance, CashAccounts, CashArticles, OrgBalance, Reports и выгрузки (rust_xlsxwriter, csv); проверка: DB-тесты проекций и сравнение выгрузок с e2e-снимками
  - Прогресс: часть a — Finance (все 14 маршрутов `FinanceApi` на доменных операциях 9.1; проекции `read::finance` — лицевой счёт и блок оплаты, кассовый журнал, ДДС; фрагменты SQL доступа к кассам перенесены из `read::sales` в `read::finance`; выгрузки журнала и ДДС в CSV и XLSX) переведена с DB-тестами на примерах `FinanceTest`, `FinanceRoutesTest` (фильтры, порядок, страница, скоуп организации и доступ к кассам, «сегодня» по `Clock`), выгрузки сверены со снимками e2e M20/M21 (XLSX разбирается `calamine`). CashAccounts, CashArticles, OrgBalance, Reports — часть b.
  - Прогресс: часть b — CashAccounts и CashArticles (все маршруты; справочники `domain::cash_accounts` — сохранение с начальным остатком через книгу и архив касс, дерево статей в два уровня; проекции `read::cash_accounts`), OrgBalance (`read::org_balance`, без кэша) и Reports (таблица `read::reports` с периодом и прошлым периодом, выгрузка CSV/XLSX с ячейками долей и чисел, книга сверена со снимком e2e M22 разбором XLSX) переведены с DB-тестами на примерах `FinanceTest`, `ReportPeriodsTest`, `ReportChangeTest`, `ReportsRoutesTest`; часть a — `FinanceApi`.
- [x] 9.3 Перевести Payments, checkout и вебхук ЮKassa (`PaymentAlreadyProcessed` → 200); проверка: тесты вебхука на повтор и неверную подпись
  - Сделано: `PaymentsApi` (`payments/initiate`), вебхук `POST /api/checkout/yookassa`, `domain::payments`, пополнение `domain::org_balance::replenish`, адаптер ЮKassa на `reqwest` за трейтом `PaymentGateway`. Подписи у уведомлений ЮKassa нет и Kotlin её не проверяет: «неверная подпись» — поддельное уведомление, которое шлюз оплаченным не подтверждает (200 без зачисления). Тесты на шлюзе-заглушке: повтор, поддельное и неизвестное уведомление, другая сумма, сбой шлюза и зачисления (500), два параллельных вебхука — одно зачисление.
- [x] 9.4 Переключить раздел; проверка: `mise run e2e` на смешанном стенде, в том числе `e2e/scenarios/money`

## 10. Раздел 6 — задачи и коммуникации

- [x] 10.1 Перевести Tasks и Notifications с DB-тестами правил видимости; проверка: `mise run check-rs`
  - Сделано: все маршруты `TasksApi` и `NotificationsApi`; агрегат `domain::tasks` (создание сотрудником и системой, права `CAN_MANAGE_TASKS`/автор/исполнитель, захват неназначенной задачи, вложения разницей, `complete_by_system` — его же вызывают медсправки), `domain::notifications` (все виды `NotificationContent` с эталонами `testdata/notifications`, которые сверяет и Kotlin `RustNotificationContentTest`), проекции `read::tasks` (видимость `CAN_VIEW_ALL_TASKS`, «только мои», неназначенные). DB-тесты на примерах `DbTasksTest`, `TaskOperationsTest`, `SystemTasksTest`, `DbTaskListViewTest`, `DbTaskDetailViewTest`, `NotificationsTest`, включая чужую организацию (клиент, исполнитель, файл, задача, уведомление). Системные задачи и уведомления воркеров — раздел 14.
- [x] 10.2 Перевести Messaging и Channels (постановка в outbox сообщений, тексты ботов в `i18n`) с тестами формата payload; проверка: `mise run check-rs`
  - Сделано: `MessagingApi` и `ChannelsApi` (все 13 маршрутов), домен `channels`, `conversations`, `deliveries`, `inbound`, `messaging`, проекции `read::messaging`, `read::channels`, проверка настроек у Telegram (`getMe` через прокси) и SMS Aero; тексты бота и ошибок провайдеров — `i18n::messaging`. Outbox сообщений — строки `messages` + `message_deliveries` без JSON-payload: формат сверяют эталон `server-rs/crates/domain/testdata/messaging/outbound.json`, тест Rust и Kotlin `RustOutboxRowsTest` (эталон доставляет `MessageDispatcher`). Исправлен снимок журнала `AuditChannelIntegrations` (интерполяция имени ломала `jsonb`) в обеих реализациях. Воркеры (диспетчер, транспорты, опрос Telegram) — задача 14.1.
- [x] 10.3 Переключить раздел; проверка: `mise run e2e` с перехватчиками провайдеров на смешанном стенде

## 11. Раздел 7 — кабинет клиента

- [x] 11.1 Перевести ClientApp и ClientAppAdmin; проекции `read/clientapp` проверяют подключённый доступ в том же SQL; проверка: DB-тесты на чужой профиль и отключённый доступ
  - Сделано: все маршруты `ClientAppApi` и `ClientAppAdminApi`; домен `domain::clientapp` (доступы, настройка с аудитом, `admin`, `connections` вместе с удалением аккаунта, «Не придём»), загрузка справки клиентом, проекции `read::clientapp` (условие `CONNECTED_ACCESS_IDS` в каждом запросе) и `read::clientapp_admin`. DB-тесты на примерах Kotlin-тестов кабинета: чужой профиль, отключённый / приглашённый / «это не я» доступ, архив, выключенный кабинет, удалённый аккаунт, чужая организация, аккаунт с профилями в нескольких организациях, приглашения. Утечек в Kotlin не найдено. `ClientAppAuthApi` (вход, сеансы, `account/delete`) — 13.2; в 11.2 на Kotlin остаются `/api/client-app/auth/`, `/api/client-app/sessions` и `/api/client-app/account/`.
- [x] 11.2 Переключить раздел — `/api/client-app/auth/…` остаётся на Kotlin; проверка: `mise run e2e` (`cabinet.spec.ts` и сценарии кабинета)

## 12. Раздел 8 — ассистент и справка

- [x] 12.1 Клиент LLM на reqwest (OpenAI-совместимый протокол и Anthropic Messages, вызов инструментов) за трейтом, сценарная модель стенда; проверка: тесты цикла инструментов на сценарной модели
- [x] 12.2 Перевести Assistant (включая импорт клиентов ассистентом); `DomainError` инструмента → JSON для модели; проверка: DB-тесты и сценарии ассистента в e2e
  - Сделано: `AssistantApi` (все 8 маршрутов), хранилище диалогов, инструменты (схемы сняты с Koog), карточка клиента, импорт CSV/XLSX/фото, перечитывание доступа перед каждой командой и инструментом; DB-тесты `assistant::tests` на сценарной модели. Инструмент `help_article` читает справку задачи 12.3 (`help::article`). Сценарии ассистента e2e (`e2e/scenarios/assistant`) пройдут на Rust при переключении раздела — задача 12.4: до него маршруты обслуживает Kotlin.
- [x] 12.3 Перенести `help/{ru,en}` и политику кабинета в `server-rs/resources/` (`include_dir`), перевести Help с тестом целостности набора статей; обновить ссылку на путь статей в `openspec/config.yaml`; проверка: тест целостности, e2e справки
- [x] 12.4 Переключить раздел, сохранив `proxy_read_timeout 190s` у `/api/assistant/`; проверка: `mise run e2e` на смешанном стенде
  - Сделано: в `deploy/nginx/prod.conf.template` и `dev/nginx/dev.conf` `location /api/assistant/` ведёт на Rust с прежним `proxy_read_timeout 190s`, справка — новая `location ~ ^/api/help/`. Переменные `AI_*`/`AI_RECOGNITION_*` `server-rs` уже получал из якоря `&server-env`, на стенде — та же заглушка LLM WireMock; правок compose и `.env.prod.example` не потребовалось.

## 13. Раздел 9 — аутентификация

- [x] 13.1 Перевести Auth (вход, регистрация, выбор филиала, сброс пароля, подтверждение почты, выход) и демо-вход с выдачей тех же токенов; проверка: DB-тесты и тест, что токен Rust принимает Kotlin-часть (пока она обслуживает воркерные хуки)
  - Сделано: все маршруты `AuthApi` (`server-rs/crates/server/src/auth/api.rs`), домен `domain::auth` (вход с блокировкой и фиктивным хешем, сессии с ротацией refresh, подтверждение почты, сброс пароля, регистрация с посевом справочников), выпуск токенов `Jwt`. Токены Rust побайтно совпадают с токенами Kotlin (тест по `kotlin_auth.json`), refresh токен Kotlin обновляется в Rust; письмо сброса сверено с Kotlin (`kotlin_section2.json`). `switch-branch` не принимает филиал вне доступных сотруднику в его организации — утечка исправлена и в Kotlin (`DbAuth.switchBranch`, тест в `AuthSessionsRoutesTest`); отличие — строгая проверка почты при регистрации (README). Демо-регистрация (`DemoAuth` + `DemoData`) перенесена в 14.2 (решение 19). nginx — 13.3.
- [x] 13.2 Перевести ClientAppAuth (коды входа, каналы доставки с переходом к следующему при `Undeliverable`); проверка: DB-тесты и e2e входа в кабинет через перехватчик
  - Сделано: все 11 маршрутов `ClientAppAuthApi` (`server-rs/crates/server/src/client_app_auth.rs`), домен `domain::clientapp::{codes, sign_in, sessions, billing}`, `org_balance::charge`, проекция `read::clientapp::sessions`, адаптеры Telegram Gateway и sms.ru `callcheck` с теми же переменными. Токены кабинета побайтно совпадают с Kotlin (тест по `kotlin_auth.json`), refresh Kotlin обновляется в Rust. Тесты: DB-тесты кодов (лимиты, попытки, одноразовость под гонкой, хеш), входа (условия, звонок, приостановка за долг, доставка), оплаты; HTTP-тесты всех маршрутов (успех, неверный и просроченный код, исчерпание попыток, `Undeliverable`, списание); адаптеры — на локальных заглушках. Канал в Kotlin один (Telegram; SMS удалён), поэтому `Undeliverable` — исход `UNDELIVERABLE` без перехода к следующему каналу. Утечек, исправимых без изменения API, не найдено; непривязанность входа звонком к запросившему — в README на обсуждение. e2e входа через перехватчик — вместе с переключением nginx в 13.3.
- [ ] 13.3 Переключить раздел (включая `location`-ы `/api/auth/…` и `/api/client-app/auth/…` с лимитами nginx); проверка: `mise run e2e` полностью

## 14. Раздел 10 — воркеры, CLI, демо, переключение

- [ ] 14.1 Перевести воркеры: доменные события (с повторами и `FailedDomainEvents`), почта, сообщения в каналы, Telegram polling, абонементы, просроченные журналы, синхронизация расписаний; тестовые хуки `jobs/run` и `drain`; проверка: DB-тесты обработчиков, e2e с `drain` и `jobs/run` против Rust
  - 14.1a сделано: исполнитель фоновых и периодических задач (`server::workers`, ошибка и паника шага — в лог, цикл живёт, остановка сбросом `JoinSet`; реестр `Job` для `jobs/run` и таймера), шина доменных событий с повторами 10 с · 2ⁿ, `failed_at` на 12-й попытке и `retry_failed` (`FailedDomainEvents`), отправка `org_emails` через SMTP (lettre, `SMTP_*` как у Kotlin), хуки `jobs/run` и `drain`. По решению 20 `serve` воркеры не запускает — включение, `SMTP_*` в сервисе `server-rs` compose и хуки в nginx стенда — 14.4. Подписчики событий в Kotlin — только `DebitReconciliation`, он и периодические задачи — 14.1c; сообщения в каналы и Telegram polling (цикл и шаг `drain`) — 14.1b. e2e не гонялся (воркеры не включены).
  - 14.1c сделано: `Workers::new(db, clock, mailbox)` подписывает сверку списаний (`server::workers::memberships`, аналог `DebitReconciliation` с уведомлением «к закрытию» и задачей «Проверить клиента») на `SessionCompleted`, `AttendanceChanged`, `AttendanceMarked` и регистрирует задачи `memberships` (15 мин, `MembershipScheduler`), `overdue-journals` (5 мин, `OverdueJournalScheduler`), `schedule-sync` (24 ч, `syncAllSchedules`); домен — `Membership::advance_calendar`, `ActiveMembership::{close_notification_due_at, mark_close_notified}`, `domain::attendance_control`, `employees::is_active`, `schedule_sync::sync` по организации; выборки — `read::memberships::due_memberships`, `read::sessions::due_journal_sessions`; правило срока журнала — `athletica_core::journal_window`. Время — только `Clock` и привязанные параметры. Новых доменных событий задачи не ставят; события на входе в тестах — эталоны Kotlin. DB-тесты по сценариям Kotlin-тестов, повтор события не дублирует списание, `jobs/run` с каждым именем на часах стенда. Утечек между организациями не найдено, `server/` не менялся. `serve` по-прежнему не запускает воркеры (14.4), e2e не гонялся.
- [ ] 14.2 Перевести `demo/` и CLI `athletica` (clap): `serve`, `admin org find|credit|debit`, `admin user` (rpassword), `admin seed`, `admin events`, с подъёмом только нужных зависимостей; проверка: тесты команд по сценариям спеки `admin-cli` (справка, неизвестная подкоманда, код возврата, отказ неинтерактивного пароля)
  - Демо сделано (решение 19): `server-rs/crates/server/src/demo/` — `DemoAuth` (`sign-up` в `DEMO_MODE` наполняет организацию профилем `small` в транзакции регистрации, сбой откатывает регистрацию), `ownerContext`, `DemoData` (симуляция по дням доменными операциями Rust), `DemoTimestamps`, `DemoPeople`, профили `small`/`medium`/`large` для будущего `admin seed`; заглушка 500 убрана. `DemoRandom` — побитовая копия `kotlin.random.Random`: `tests/demo.rs` с зерном 1 и датой эталона совпадает с Kotlin по всем пробам `kotlin_demo.json` (60 клиентов, 6 групп, 398 занятий, 174 продажи и абонемента, 1527 отметок, 149 оплат, 31 задача, события `AttendanceMarked`/`SessionCompleted`/`SessionCancelled`); HTTP-тесты `tests/auth.rs`: демо-регистрация — 200, рабочие токены, `demo: true`; без демо данных нет; сбой посередине наполнения — ни организации, ни пользователя, ни письма. Отличие — аудит кастомных полей и переходов занятий (README). Осталось: CLI.
- [ ] 14.3 Baseline-миграция `0001_baseline.sql` из `pg_dump --schema-only` без таблиц Liquibase, `sqlx migrate` в `serve`, мигратор-фикстура тестов переключена на baseline; проверка: схема baseline совпадает со схемой Liquibase (сравнение дампов), `serve` применяет миграции на пустой базе
- [ ] 14.4 Убрать Kotlin-сервис из compose, nginx (прод, стенд, dev) и `docker.yml`, `SENTRY_DSN` из `deploy/.env.prod.example` и `deploy/DEPLOY.md`, временные `/api/test/rs/clock` и двойной `setDate`; проверка: `mise run e2e` полностью на одном Rust-сервере
- [ ] 14.5 Удалить `server/`, `typespec/emitters/ktor`, `typespec/bindings/kotlin.tsp`; переименовать `server-rs/` в `server/`; обновить `mise.toml`, CI, `.dockerignore`, `scripts/`, `e2e/stand`; проверка: `mise run check-rs`, `mise run generate` без изменений, `mise run e2e` зелёные
- [ ] 14.6 Обновить `CLAUDE.md` (Mandatory Checks, структура, примеры кода на Rust), `docs/` целиком, `README.md`, `typespec/README.md`, `e2e/README.md`, README клиентов (`crm/web`, `cabinet/web`, `cabinet/android`), `deploy/DEPLOY.md`, комментарии о Ktor в `vite.config.ts`; проверка: в `*.md` вне `openspec/` нет ссылок на Gradle, Ktor и `.kt`-пути, описанные команды выполняются

## Workflow follow-up

- Изменение большое: каждую группу 1–14 вести отдельной веткой и PR, отмечая задачи здесь.
- После раздела 10 архивировать изменение; требования `api-server` про сосуществование (общие сессии,
  единое время стенда) снять отдельным изменением, оставив соответствие контракту и язык ответов.
