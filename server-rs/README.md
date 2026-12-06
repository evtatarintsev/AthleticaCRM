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

`core` (ID, `Money`, умные конструкторы, `AppError`, `Clock`, `Lang`, права), каркас `i18n` и общий HTTP-слой
ошибок и разбор `Accept-Language` в `server` (`http.rs`, `lang.rs`) — группа 3; `api`, `domain`, `read` пока заглушки. Проверить граф:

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

DB-тесты (с группы 3) берут Postgres по `TEST_DATABASE_URL`: локально — из `dev/` compose, в CI —
service-контейнер job'а `.github/workflows/server-rs.yml`.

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
