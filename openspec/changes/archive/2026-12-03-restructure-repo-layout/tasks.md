# Tasks

## 1. Подготовка

- [x] 1.1 Сделать rebase ветки `chore/restructure-repo-layout` на `master` после мержа `feat/typespec-emitters`; проверка: `git log master..` содержит только коммиты этого изменения

## 2. Удаление `mobile/`

- [x] 2.1 Удалить `mobile/`, задачу `deploy-android` из `mise.toml` и раздел «Mobile App» вместе с блоком проверок `mobile/` из `CLAUDE.md`; проверка: `git grep -nE '(^|[^/])mobile/'` за пределами `openspec/` ничего не находит

## 3. Сервер — самостоятельный Gradle-проект

- [x] 3.1 Перенести через `git mv` в `server/` файлы `gradlew`, `gradlew.bat`, `gradle/`, `gradle.properties` и `bin/athletica` (в `server/bin/`); удалить `local.properties` из индекса, если он там есть
- [x] 3.2 Создать `server/settings.gradle.kts` (имя проекта, foojay, `mavenCentral`) и перенести в `server/build.gradle.kts` настройки ktlint и opt-in из корневого `build.gradle.kts`; удалить корневые `build.gradle.kts` и `settings.gradle.kts`, а из `libs.versions.toml` убрать Android-, Compose- и KMP-записи; проверка: в `server/` проходят `./gradlew build` и `./gradlew ktlintFormat`, и после форматирования нет диффа
- [x] 3.3 Поправить `server/bin/athletica` под `gradlew` в `server/` (`shadowJar`, `build/libs/athletica.jar`) и `_.path` в `mise.toml`; проверка: `mise run admin -- --help` из корня печатает справку
- [x] 3.4 Перенести `Dockerfile.server` в `server/Dockerfile` с контекстом `server/`, добавить `server/.dockerignore`, удалить корневой `.dockerignore`; проверка: `docker build server` собирает образ, а `docker run --rm <образ> --help` печатает справку CLI
- [x] 3.5 Обновить пути в `CLAUDE.md` (Mandatory Checks, Quick Start, «Running the Server and CLI», «Modules»), `docs/cli.md` и `docs/ai-assistant.md` (запуск Gradle из `server/`); проверка: каждая команда в разделах Quick Start и Mandatory Checks выполняется как записано

## 4. Веб-клиенты

- [x] 4.1 `git mv web crm/web`; проверка: в `crm/web` проходят `npm ci`, `npm run format` без диффа и `npm run check`
- [x] 4.2 `git mv cabinet cabinet-tmp && mkdir cabinet && git mv cabinet-tmp cabinet/web`; проверка: в `cabinet/web` проходят `npm ci`, `npm run format` без диффа и `npm run check`
- [x] 4.3 Поправить пути вывода в `typespec/tspconfig.yaml` (`crm/web/...`, `cabinet/web/...`); проверка: `mise run typespec-test` и `mise run generate` проходят, `git status` не показывает изменений в сгенерированных каталогах
- [x] 4.4 Обновить задачи `build`, `format`, `test`, `web`, `cabinet`, `generate:*` в `mise.toml` и путь `[web/**]` в `.editorconfig`; проверка: `mise run build` и `mise run format` из корня проходят
- [x] 4.5 Обновить пути в `CLAUDE.md` («Web Client», Mandatory Checks, typespec), `crm/web/README.md`, `cabinet/web/README.md` и `cabinet/web/eslint.config.js` (комментарий); проверка: `git grep -nE '\`(web|cabinet)/'` вне `openspec/` находит только новые пути

## 5. Окружения `dev/` и `deploy/`

- [x] 5.1 Перенести `docker-compose.dev.yaml` в `dev/docker-compose.yaml` (без `name:`) и `nginx/dev.conf`, `nginx/gen-dev-cert.sh` в `dev/nginx/`; поправить том лендинга на `../crm/web/landing`, пути в `gen-dev-cert.sh`, `.gitignore` (`**/nginx/certs/`) и задачу `compose` (`dir = "dev"`, имя проекта — `COMPOSE_PROJECT_NAME` в `[env]` `mise.toml`); проверка: с переменными из `mise.local.toml` и без корневого `.env` `mise run compose` поднимает окружение, `mise run server` подключается к базе, а `https://athletica.crm` отдаёт лендинг
- [x] 5.2 Перенести в `deploy/` файлы `docker-compose.prod.yaml`, `nginx/prod.conf.template`, `.env.prod.example`, `DEPLOY.md`, `deploy_to_stand.sh` и `scripts/*.sh` (в `deploy/scripts/`); оставить в `.gitignore` правило `.env.prod` без каталога; проверка: `docker compose -f deploy/docker-compose.prod.yaml config` проходит без ошибок
- [x] 5.3 Поправить `deploy/scripts/setup-server.sh` (запуск из `deploy/`) и `deploy/deploy_to_stand.sh` (запуск из `deploy/`, сборка `../server`, `../crm/web`, `../cabinet/web`); проверка: `bash -n` для обоих скриптов и `deploy/scripts/test-renew-certificates.sh` проходят
- [x] 5.4 В `.github/workflows/docker.yml` поменять контексты сборки (`server`, `crm/web`, `cabinet/web`), а в шаге копирования поставить источник `deploy/...` и `strip_components: 1`; проверка: `actionlint` (или просмотр `act -n`) не находит ошибок, а состав и пути файлов на сервере совпадают с таблицей в `DEPLOY.md`
- [x] 5.5 Обновить пути в `DEPLOY.md`, `README.md` (dev-окружение, переменные в `mise.local.toml` со списком нужных ключей, сертификат, разовые `git clean -fdX` для старых каталогов и имя compose-проекта) и `CLAUDE.md` (Environment Variables, e2e); проверка: команды из README для dev-окружения выполняются как записано

## 6. CI и e2e

- [x] 6.1 Обновить `paths`, `working-directory` и `cache-dependency-path` в `web.yml`, `cabinet.yml`, `contracts.yml` и `typespec.yml` (имена файлов и job не меняются, чтобы не трогать branch protection); проверка: каждый workflow ссылается только на существующие пути (`git ls-files` по каждому шаблону `paths` не пуст)
- [x] 6.2 Поправить `e2e/stand/run.sh` (`-f deploy/docker-compose.prod.yaml`), оверлей `e2e/stand/docker-compose.e2e.yaml` (пути `../server`, `../crm/web`, `../cabinet/web`, `../e2e`, `../crm/web/src`, `../cabinet/web/src/i18n`), `e2e/tsconfig.json`, импорты в `e2e/support/*.ts`, `e2e/README.md` и `e2e/eslint.config.js`; проверка: в `e2e/` проходят `npm run format` без диффа и `npm run check`

## 7. Итоговая проверка

- [x] 7.1 Прогнать `mise run e2e`: стенд собирается из новых путей, смоук-набор зелёный
- [x] 7.2 Убедиться, что в корне остались только `server/`, `crm/`, `cabinet/`, `typespec/`, `e2e/`, `dev/`, `deploy/`, `docs/`, `openspec/`, `mise.toml`, `CLAUDE.md`, `README.md` и служебные dot-файлы, и что `git grep -nE 'docker-compose\.(dev|prod)\.yaml|Dockerfile\.server|(^|[^/])nginx/(dev|prod)'` вне `openspec/` находит только новые пути

## Workflow follow-up

- После мержа проверить первый автодеплой: на сервере в `/opt/athletica-crm` лежат те же файлы по тем же путям, сервисы перезапущены.
- Решить судьбу изменений `client-mobile-android` и `client-mobile-ios`.
- Заархивировать изменение после ревью.
