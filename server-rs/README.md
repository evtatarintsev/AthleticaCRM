# server-rs — Rust-сервер

Rust-реализация сервера, на которую раздел за разделом переводится `server/` (Kotlin/Ktor).
Решения и порядок работ — `openspec/changes/rust-server-migration/` (`design.md`, `tasks.md`).
До переключения оба сервера работают с одной базой, nginx отправляет на Rust переведённые разделы.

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
`AppState`, аутентификация (`auth/`), тестовый хук часов и `athletica serve` — группа 3; `api`, `domain`, `read`
пока заглушки. Проверить граф:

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
mise run check-rs        # cargo fmt --check, clippy -D warnings, cargo nextest run, check-clock-rs
mise run check-clock-rs  # бизнес-время только через Clock
```

Из `server-rs/`:

```bash
cargo build
cargo nextest run                     # все тесты
cargo nextest run -p domain           # тесты одного крейта
cargo fmt --all                       # форматирование
```

Правила кода (design.md, D16): clippy с `-D warnings` и `unwrap_used`/`expect_used` (в тестах разрешены,
`clippy.toml`), `missing_docs` — документация на русском у публичных элементов (`[workspace.lints]` в `Cargo.toml`).

`check-clock-rs` (design.md, D8) запрещает `Timestamp::now()`, `Zoned::now()`, `SystemTime::now()` вне
`server/src/main.rs`, реализаций часов `core/src/clock*`, каталогов `security/`, `auth/`, `clientapp/codes/`
и `assistant/provider/`, а также `now()`/`CURRENT_DATE`/`CURRENT_TIMESTAMP` (ключевые слова SQL — заглавными) в `domain` и `read`, кроме
очередей `domain/src/events/` и `domain/src/mail/`.

## Запуск

```bash
cargo run --bin athletica -- serve   # из server-rs/; переменные окружения — как у Kotlin (application.conf)
```

Сервер читает те же переменные, что `application.conf`: `PORT`, `POSTGRES_URL` (JDBC-адрес
`jdbc:postgresql://…`), `POSTGRES_USER`, `POSTGRES_PASSWORD`, `JWT_SECRET`, `E2E_TEST_HOOKS_TOKEN` — пока только
их; переменные остальных подсистем добавляются вместе с разделами. Уровень журнала — `RUST_LOG` (по умолчанию `info`).
Миграции не запускаются: схемой владеет Kotlin/Liquibase (design.md, D12). Отладочная сборка — режим разработки
(`JWT_SECRET` по умолчанию допустим), release-сборка без надёжного `JWT_SECRET` не стартует, как Kotlin без
`-Dio.ktor.development=true`. С `E2E_TEST_HOOKS_TOKEN` часы тестовые и есть `POST /api/test/clock`.

Рядом с Kotlin в dev — `mise run server-rs` из корня (порт 8081; dev-nginx отправляет на него переведённые разделы,
`dev/nginx/dev.conf`), образ — `Dockerfile` (distroless, пользователь `nonroot`). Схема сосуществования, перевод и
откат раздела — `deploy/DEPLOY.md`, раздел 9. Мобильные кабинеты в dev ходят на Kotlin `:8080` напрямую, минуя
dev-nginx: при переводе раздела 7 их адрес API надо перевести на dev-nginx.

## DB-тесты

DB-тесты берут Postgres по `TEST_DATABASE_URL` (пользователь с правом `CREATEDB`): локально — из `dev/` compose,
в CI — service-контейнер job'а `.github/workflows/server-rs.yml`:

```bash
export TEST_DATABASE_URL=postgres://athletica:secret@localhost:5433/postgres   # dev/ compose
```

Фикстура — `athletica_core::testing` (фича `test-support`, подключается в `[dev-dependencies]`):
`TestDb::new().await?` даёт свою базу на тест (`db.pool`), созданную `CREATE DATABASE … TEMPLATE` из шаблона
`athletica_tpl_<хеш файлов схемы>`, и удаляет её при drop. Шаблон наполняется файлами Liquibase
`server/src/main/resources/db/changelog/changes/*.sql` по имени, файл — одним `raw_sql`, и создаётся один раз
на набор файлов под advisory lock; изменение файла схемы даёт новый шаблон, старые можно удалить руками.
`employee_ctx(org_id)` — контекст сотрудника для тестов, аналог Kotlin `employeeContext()`.

Даты и время jiff в sqlx — обёртки крейта `jiff-sqlx` (`timestamptz`, `timestamp`, `date`, `time`, `interval`):
привязка `.bind(now.to_sqlx())` (трейт `jiff_sqlx::ToSqlx`), чтение — поле или `query_scalar` типа
`jiff_sqlx::Timestamp` и `.to_jiff()`. Строки с `::timestamptz` не нужны.

Сверка схемы шаблона со схемой Liquibase (тест `template_schema_matches_liquibase`, в обычный прогон не входит):
базу мигрирует Kotlin, дампы снимает `pg_dump` версии не ниже сервера (в `dev/` — PostgreSQL 18):

```bash
docker exec dev-postgres-1 psql -U athletica -d postgres -c 'CREATE DATABASE athletica_liquibase'
POSTGRES_URL=jdbc:postgresql://127.0.0.1:5433/athletica_liquibase PORT=18080 JAVA_OPTS=-Dio.ktor.development=true \
  server/bin/athletica serve   # из корня; остановить после «Responding at»
LIQUIBASE_DATABASE_URL=postgres://athletica:secret@localhost:5433/athletica_liquibase \
  PG_DUMP=/path/to/pg_dump cargo nextest run -p server --run-ignored only template_schema
```

`PG_DUMP` — команда целиком, например обёртка над `docker run --rm postgres:18-alpine3.23 pg_dump`, если
локальный `pg_dump` старше сервера (адреса баз в ней переписываются на `host.docker.internal`).

Токены и хеш пароля, выданные Kotlin, — `crates/server/tests/fixtures/kotlin_auth.json`; генератор рядом
(`GenerateRustAuthFixture.kt`, запуск описан в его KDoc).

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
