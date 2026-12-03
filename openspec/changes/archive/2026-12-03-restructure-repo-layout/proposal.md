# Proposal

## Why

От Kotlin Multiplatform отказались: модуль `shared` удалён, `mobile/` не собирается, а общий контракт
клиентов и сервера теперь задаёт спека `typespec/`. Корневой Gradle-проект держится только ради `:server`
и выключенного `:mobile`, а продукты (CRM и кабинет клиента) и окружения (dev, деплой) лежат в корне
вперемешку. Нативные приложения для iOS и Android будут писаться отдельно, и под них нужна понятная раскладка.

## What Changes

- `server/` остаётся в корне: это общий бэкенд CRM и кабинета (кабинет в основном читает данные CRM, а его
  команды всё равно попадают в CRM). Сервер становится самостоятельным Gradle-проектом: в `server/` переезжают
  `settings.gradle.kts`, wrapper, `gradle/libs.versions.toml`, `gradle.properties`, содержимое корневого
  `build.gradle.kts`, `bin/athletica`, а `Dockerfile.server` становится `server/Dockerfile`. Миграции и
  документация сервера остаются на своих местах.
- **BREAKING** (для разработчиков): корневой Gradle убирается, и `./gradlew` теперь запускается из `server/`.
- `web/` переезжает в `crm/web/` вместе с лендингом.
- `cabinet/` переезжает в `cabinet/web/`.
- `mobile/` (KMP: Android и iOS) удаляется целиком. Нативные `cabinet/{android,ios}` и `crm/{android,ios}`
  появятся отдельными изменениями, а пустые каталоги под них сейчас не создаются.
- `dev/` собирает локальное окружение: compose, dev-конфиг nginx, сертификаты и их генератор.
- `deploy/` собирает всё, что уходит на сервер, в той же раскладке, что на сервере: prod-compose, шаблон nginx,
  скрипты установки и продления сертификатов, пример `.env`, `DEPLOY.md`, `deploy_to_stand.sh`.
- В корне остаются `typespec/`, `e2e/`, `docs/`, `openspec/` и `mise.toml` (единая точка входа в задачи).
- Пути обновляются во всех потребителях: CI, вывод эмиттеров typespec, compose-файлы и оверлей e2e,
  импорты e2e из исходников клиентов, `.editorconfig`, `.gitignore`, `CLAUDE.md`, README, `DEPLOY.md` и
  `docs/`. Раздел «Mobile App» из `CLAUDE.md` удаляется.
- Поведение продукта не меняется: перенос делается через `git mv`, логика не трогается.

## Capabilities

### New Capabilities

Нет. Это перенос файлов и правка инструментов без изменения поведения системы, поэтому у изменения
`skip_specs: true`.

### Modified Capabilities

Нет.

## Impact

- Разработчики: команды Gradle выполняются из `server/` (или через `mise run`), dev-окружение поднимается из `dev/`.
- CI: в `.github/workflows/*` меняются фильтры `paths`, `working-directory`, Docker-контексты и пути генерации в `contracts.yml`.
- Деплой: раскладка файлов на сервере (`/opt/athletica-crm`) и cron-задача не меняются, меняется только
  источник копирования в `docker.yml`, `setup-server.sh` и `deploy_to_stand.sh`.
- Образы: имена образов и сервисов в compose не меняются, меняются только контексты сборки.
- Незавершённые изменения `client-mobile-android` и `client-mobile-ios` описывают KMP-подход и после удаления
  `mobile/` устаревают. Их судьба решается отдельно (см. design.md, «Open Questions»).
- Переписывание сервера на Rust в это изменение не входит.
