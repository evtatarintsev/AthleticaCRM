# Proposal

## Why

Сервер на Kotlin/JVM (~44 тыс. строк, 237 операций API) требует много памяти и долго стартует,
а сильные гарантии типов держатся на соглашениях и ревью, а не на компиляторе. Продакшена ещё нет,
поэтому переписать сервер на Rust сейчас дешевле всего: нет данных для миграции и нет обратной
совместимости со старыми клиентами — контракт задаёт спека `typespec/main.tsp`.

## What Changes

- Новый сервер на Rust в `server-rs/` (cargo workspace) реализует ту же спеку API 1:1: те же пути, схемы,
  коды ошибок, локализации, тестовые хуки стенда.
- Переезд постепенный (strangler): Rust-сервер работает рядом с Kotlin на той же БД, nginx переводит
  на него разделы API по одному; после каждого раздела e2e прогоняется на смешанном стенде.
- Новый эмиттер `typespec/emitters/axum` и привязки типов `typespec/bindings/rust.tsp`: модели, трейты
  `XxxApi` и роутеры генерируются из спеки, как сейчас для Ktor.
- Kotlin на время переезда замораживается: только исправления ошибок; фичи в переведённых разделах
  делаются в Rust.
- Порядок: скелет → справочники → организация и сотрудники → клиенты → группы и посещаемость →
  финансы → задачи и мессенджинг → кабинет клиента → ассистент и справка → аутентификация →
  фоновые воркеры, CLI `admin`, демо → переключение.
- Переключение: 107 миграций Liquibase схлопываются в один baseline для `sqlx migrate`, Kotlin-сервер,
  ktor-эмиттер и `kotlin.tsp` удаляются, `server-rs/` переименовывается в `server/`. **BREAKING** для
  инструментов разработки (Gradle-команды, `server/bin/athletica`), не для API.

## Capabilities

### New Capabilities

- `api-server`: реализация HTTP API по спеке — соответствие контракту, язык ответов, общие сессии и
  тестовое время для нескольких реализаций, один владелец схемы БД и фоновых очередей.

### Modified Capabilities

Нет. Наблюдаемое поведение `admin-cli`, `e2e-test-hooks`, `help-center` и остальных возможностей не
меняется: их требования переносятся в Rust без изменений и проверяются теми же e2e-сценариями.

## Impact

- Код: новый `server-rs/`; в конце удаляются Kotlin `server/`, `typespec/emitters/ktor`,
  `typespec/bindings/kotlin.tsp`.
- Деплой: второй контейнер в `deploy/docker-compose.prod.yaml`, маршрутизация разделов в
  `deploy/nginx/prod.conf.template`, оверлей стенда e2e; переменные окружения те же, что в
  `application.conf` (кроме Sentry — не переносится).
- Инструменты: `mise.toml` (Rust toolchain, задачи `check-rs`, `server`, `admin`), CI-job для Rust,
  раздел «Mandatory Checks» и описание архитектуры в `CLAUDE.md`, `docs/`.
- e2e: `setDate` ставит время обеим реализациям, пока они сосуществуют.
- Зависимости: tokio, axum, tower-http, sqlx, serde, jiff, tracing, jsonwebtoken, argon2, object_store,
  lettre, reqwest, csv, calamine, rust_xlsxwriter, clap, uuid, thiserror/anyhow.
